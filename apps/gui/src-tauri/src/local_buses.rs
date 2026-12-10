//! Host-side `SharedBus` instances for `local-virtual-bus`
//! definitions (ADR 0021).
//!
//! The *virtual bus* is a project-scoped
//! resource ([`crate::project::LocalVirtualBusDef`]) separate from
//! the *bindings* that observe it. The registry owns one
//! [`SharedBus`] per definition and tracks any bridges configured on
//! it. Per-binding participants are not owned here — they're owned
//! by the in-process session that the host opens for a binding via
//! [`LocalBusRegistry::attach_participant`], which mirrors what
//! `cannet_client::connect_and_subscribe` does for a remote session.
//!
//! Lifetimes:
//! - **virtual bus**: instantiated on project open ([`Self::create`]),
//!   dropped on project close. Owns its bridges. A vbus has no
//!   user-configurable bitrate — `SharedBus`'s arbitration timing
//!   comes from a fixed [`default_vbus_config`] applied at create
//!   time and never changes for the bus's lifetime.
//! - **session participants**: held by the in-process session in
//!   `lib.rs`. Dropped with the session.
//!
//! Bridges:
//!   * The host opens a `cannet-client` session to the bridge's
//!     `remote_address`.
//!   * The session's [`FrameReceiver`] is the bridge's
//!     `CanFrameSource`; its [`SessionTransmitter`] is wrapped in a
//!     thin adapter that becomes the bridge's `CanFrameSink`.
//!   * [`SharedBus::attach_bridge`] returns a [`BridgeHandle`] that we
//!     hold for the life of the bridge. Dropping it tears the bridge
//!     down (the ingress / egress threads detach and self-terminate).

use std::collections::HashMap;
use std::sync::Mutex;

use cannet_client::{
    connect_and_subscribe, ConnectConfig, ConnectionError, SessionHandle, SessionTransmitter,
    Subscription,
};
use cannet_core::{
    BridgeHandle, BusConfig, CanFrame, CanFrameSink, LocalSink, LocalSource, SharedBus,
};

use crate::project::{BridgeSpec, LocalVirtualBusDef};

/// Channel id stamped onto frames carried over a vbus bridge — the
/// trace store uses `channel` for paging granularity and per-source
/// routing (`bus_id` carries the logical assignment), so a fixed
/// channel per bridge is fine.
const LOCAL_BUS_CHANNEL: u8 = 0;

/// One installed bridge on a local virtual bus.
struct InstalledBridge {
    /// Display name (matches the `BridgeSpec.name`).
    name: String,
    /// `cannet-client` session backing the bridge. Dropping `_session`
    /// disconnects from the remote.
    _session: SessionHandle,
    /// Drop to detach the bridge from the bus. The
    /// `BridgeHandle::drop` is non-blocking (cannet-core makes the
    /// ingress / egress threads self-terminate); see ADR 0021 §
    /// *Bridge teardown*.
    _bridge: BridgeHandle,
}

/// One live local virtual bus.
struct LocalBus {
    /// The shared bus primitive. We keep the [`SharedBus`] alive for
    /// the lifetime of the [`LocalBus`].
    bus: SharedBus,
    /// Display name (matches `LocalVirtualBusDef.name` at the moment
    /// of creation; not updated when the project renames the bus —
    /// the host doesn't need it for routing).
    #[allow(dead_code)]
    name: String,
    /// Installed bridges keyed by name.
    bridges: HashMap<String, InstalledBridge>,
}

/// Registry of host-side `SharedBus` instances, keyed by
/// `virtual_bus_id`. Wraps a [`Mutex`] so it can live inside
/// `AppState` and be addressed from Tauri commands.
#[derive(Default)]
pub struct LocalBusRegistry {
    inner: Mutex<HashMap<String, LocalBus>>,
}

impl LocalBusRegistry {
    /// Instantiate a [`SharedBus`] for `virtual_bus_id`. Errors if
    /// one already exists for that id.
    pub fn create(
        &self,
        virtual_bus_id: &str,
        name: &str,
        config: BusConfig,
    ) -> Result<(), String> {
        let mut guard = self.inner.lock().expect("local-bus registry poisoned");
        if guard.contains_key(virtual_bus_id) {
            return Err(format!(
                "local virtual bus {virtual_bus_id:?} already exists",
            ));
        }
        let bus = SharedBus::new(config);
        guard.insert(
            virtual_bus_id.to_string(),
            LocalBus {
                bus,
                name: name.to_string(),
                bridges: HashMap::new(),
            },
        );
        Ok(())
    }

    /// Drop a registered virtual bus and every bridge attached to it.
    /// Returns `true` if it existed.
    pub fn drop_bus(&self, virtual_bus_id: &str) -> bool {
        let mut guard = self.inner.lock().expect("local-bus registry poisoned");
        guard.remove(virtual_bus_id).is_some()
    }

    /// Drop every registered bus. Called on project-close /
    /// project-replace.
    pub fn drop_all(&self) {
        let mut guard = self.inner.lock().expect("local-bus registry poisoned");
        guard.clear();
    }

    /// Attach a fresh participant on `virtual_bus_id` and return its
    /// [`LocalSink`] + [`LocalSource`] pair. The session that called
    /// this owns both for its lifetime: it transmits through the sink
    /// and pumps frames out of the source into the trace store. This
    /// is the in-process analogue of [`connect_and_subscribe`].
    pub fn attach_participant(
        &self,
        virtual_bus_id: &str,
    ) -> Result<(LocalSink, LocalSource), String> {
        let guard = self.inner.lock().expect("local-bus registry poisoned");
        let entry = guard
            .get(virtual_bus_id)
            .ok_or_else(|| format!("no local virtual bus {virtual_bus_id:?}"))?;
        Ok(entry.bus.attach_participant())
    }

    /// Open a `cannet-client` session against `spec.remote_address`
    /// and attach a bridge on the named virtual bus. The remote's
    /// listing decides how to subscribe: a factory there (ADR 0021)
    /// gives the bridge a participant of its own.
    ///
    /// `config` says how that server is reached — the caller plans it
    /// from what the host has stored for the address (ADR 0041), because
    /// the registry has no view of the trust store and a bridge must not
    /// be the one connection that skips it.
    pub fn attach_bridge(
        &self,
        virtual_bus_id: &str,
        spec: &BridgeSpec,
        config: &ConnectConfig,
    ) -> Result<(), String> {
        let subscription = remote_subscription(spec, config)?;
        let mut guard = self.inner.lock().expect("local-bus registry poisoned");
        let entry = guard
            .get_mut(virtual_bus_id)
            .ok_or_else(|| format!("no local virtual bus {virtual_bus_id:?}"))?;
        if spec.name.is_empty() {
            return Err("bridge name must be non-empty".into());
        }
        if entry.bridges.contains_key(&spec.name) {
            return Err(format!(
                "bridge {:?} already installed on {virtual_bus_id:?}",
                spec.name,
            ));
        }
        let session =
            connect_and_subscribe(config, vec![subscription]).map_err(|e: ConnectionError| {
                format!("bridge {:?} failed to connect: {e}", spec.name)
            })?;
        let effective_id = session
            .subscriptions()
            .first()
            .map(|s| s.effective_id().to_string())
            .ok_or_else(|| format!("bridge {:?}: no resolved subscription", spec.name))?;
        let (handle, receiver, transmitter) = session.into_parts();
        let sink = SessionSink {
            transmitter,
            interface_id: effective_id,
        };
        let bridge = entry.bus.attach_bridge(&spec.name, sink, receiver);
        entry.bridges.insert(
            spec.name.clone(),
            InstalledBridge {
                name: spec.name.clone(),
                _session: handle,
                _bridge: bridge,
            },
        );
        Ok(())
    }

    /// Detach a bridge by name. Returns `true` if it existed.
    pub fn detach_bridge(&self, virtual_bus_id: &str, name: &str) -> Result<bool, String> {
        let mut guard = self.inner.lock().expect("local-bus registry poisoned");
        let entry = guard
            .get_mut(virtual_bus_id)
            .ok_or_else(|| format!("no local virtual bus {virtual_bus_id:?}"))?;
        Ok(entry.bridges.remove(name).is_some())
    }

    /// Snapshot of the registered virtual-bus ids.
    pub fn bus_ids(&self) -> Vec<String> {
        let guard = self.inner.lock().expect("local-bus registry poisoned");
        guard.keys().cloned().collect()
    }

    /// Names of the bridges installed on `virtual_bus_id` (empty if
    /// the bus isn't registered).
    pub fn bridge_names(&self, virtual_bus_id: &str) -> Vec<String> {
        let guard = self.inner.lock().expect("local-bus registry poisoned");
        guard
            .get(virtual_bus_id)
            .map(|b| b.bridges.values().map(|br| br.name.clone()).collect())
            .unwrap_or_default()
    }
}

/// Re-instantiate every host-side virtual bus from the project's
/// definitions, applying each def's persistent bridges. Existing
/// buses are dropped first. Per-binding session participants are
/// **not** opened here — that happens on Connect, the same way a
/// remote session would.
///
/// `connect` plans how each bridge's remote server is reached; a bridge
/// whose address the host cannot plan for is reported as an error
/// alongside the others rather than silently dialled unprotected.
pub fn replay(
    registry: &LocalBusRegistry,
    defs: &[LocalVirtualBusDef],
    connect: &dyn Fn(&str) -> Result<ConnectConfig, String>,
) -> Vec<String> {
    registry.drop_all();
    let mut errors = Vec::new();
    for def in defs {
        if let Err(e) = registry.create(&def.id, &def.name, default_vbus_config()) {
            errors.push(format!("create vbus {:?}: {e}", def.id));
            continue;
        }
        for bridge in &def.bridges {
            let attached = connect(&bridge.remote_address)
                .and_then(|config| registry.attach_bridge(&def.id, bridge, &config));
            if let Err(e) = attached {
                errors.push(format!(
                    "attach bridge {:?} on vbus {:?}: {e}",
                    bridge.name, def.id,
                ));
            }
        }
    }
    errors
}

/// The subscription a bridge to `spec.interface` calls for, read from
/// what the remote lists: a factory subscription for a factory, an
/// ordinary one otherwise — including an id the remote does not list,
/// which its refusal then reports.
fn remote_subscription(spec: &BridgeSpec, config: &ConnectConfig) -> Result<Subscription, String> {
    // A thread of its own: the caller may already be inside a tokio
    // runtime (a blocking-pool worker), where starting another panics.
    let list_config = config.clone();
    let listed = std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?
            .block_on(cannet_client::list_interfaces(&list_config))
            .map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "listing the remote's interfaces panicked".to_string())?
    .map_err(|e| {
        format!(
            "bridge {:?} failed to list the remote's interfaces: {e}",
            spec.name
        )
    })?;
    Ok(match listed.iter().find(|i| i.id == spec.interface) {
        Some(interface) => Subscription::for_interface(interface, LOCAL_BUS_CHANNEL),
        None => Subscription::new(spec.interface.clone(), LOCAL_BUS_CHANNEL),
    })
}

/// Fixed [`BusConfig`] used for every host-side virtual bus.
/// `SharedBus` needs *a* bus configuration for its arbitration timing,
/// but a vbus is in-process and not a model of a real wire — so the
/// user never sees this value and there's no point exposing it.
#[must_use]
pub fn default_vbus_config() -> BusConfig {
    BusConfig::classic_500k()
}

/// Adapter: a [`SessionTransmitter`] satisfies [`CanFrameSink`] by
/// forwarding `submit` calls to `transmit` with the bridge's
/// effective interface id.
struct SessionSink {
    transmitter: SessionTransmitter,
    interface_id: String,
}

#[derive(Debug)]
pub struct BridgeSinkClosed;

impl std::fmt::Display for BridgeSinkClosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bridge session closed")
    }
}

impl std::error::Error for BridgeSinkClosed {}

impl CanFrameSink for SessionSink {
    type Error = BridgeSinkClosed;

    fn submit(&mut self, frame: CanFrame) -> Result<(), Self::Error> {
        self.transmitter
            .transmit(&self.interface_id, &frame)
            .map_err(|_| BridgeSinkClosed)
    }
}

use tauri::{AppHandle, Manager, State};

use crate::app_state::AppState;
use crate::project;
use crate::{sys_debug, sys_info, sys_warn};

// local-virtual-bus commands (ADR 0021)
// ------------------------------------------------------------------
//
// Lifecycle: the GUI calls [`replay_local_virtual_buses`] on every
// project open / new / close. Mid-session edits go through the
// `create_local_virtual_bus` / `drop_local_virtual_bus` /
// `attach_*` / `detach_*` commands for live updates.

/// Rebuild every host-side virtual-bus instance from the project's
/// definitions, and attach observers for each
/// `local-virtual-bus` binding (ADR 0021). Existing instances are
/// dropped first.
///
/// `async` + [`off_async_workers`](crate::sampling::off_async_workers):
/// each bridge in the replayed set opens a `cannet-client` session and
/// **blocks until the remote handshake answers or its connect deadline
/// expires**, exactly as [`attach_local_bus_bridge`] does (ADR 0048).
#[tauri::command]
// Returns `Result` for IPC-command uniformity even though replay only
// logs per-bus errors and always succeeds overall.
#[allow(clippy::unnecessary_wraps)]
pub(crate) async fn replay_local_virtual_buses(
    app: AppHandle,
    defs: Vec<project::LocalVirtualBusDef>,
) -> Result<Vec<String>, String> {
    crate::sampling::off_async_workers(move || {
        let state = app.state::<AppState>();
        let errors = replay(&state.local_buses, &defs, &|address| {
            crate::connect_flow::config_for(&app, address)
        });
        for err in &errors {
            sys_warn!(&app, "virtual-bus", "{err}");
        }
        let ids = state.local_buses.bus_ids();
        sys_debug!(
            &app,
            "virtual-bus",
            "replayed {} local virtual bus(es)",
            ids.len(),
        );
        Ok(ids)
    })
    .await
}

/// Create a virtual bus. The GUI calls this from the project
/// panel's *Add virtual bus* action. The vbus has no user-
/// configurable bitrate (see `LocalVirtualBusDef`); the host applies
/// a fixed default to `SharedBus` internally.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn create_local_virtual_bus(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    state
        .local_buses
        .create(&id, &name, default_vbus_config())?;
    sys_info!(&app, "virtual-bus", "created virtual bus {id} ({name})");
    Ok(())
}

/// Drop a virtual bus by id. Every observer and bridge attached to
/// it tears down with it.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn drop_local_virtual_bus(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    if state.local_buses.drop_bus(&id) {
        sys_info!(&app, "virtual-bus", "dropped virtual bus {id}");
        Ok(())
    } else {
        Err(format!("no virtual bus {id:?}"))
    }
}

/// Attach a bridge to a virtual bus. The bridge opens a
/// `cannet-client` session against `spec.remote_address`.
///
/// `async` + [`off_async_workers`](crate::sampling::off_async_workers):
/// attaching spawns the session thread and **blocks on the handshake**
/// until the remote answers or the connect deadline expires, which is
/// the network's latency on the IPC thread (ADR 0048). The remote
/// connect command is `async` for the same reason.
#[tauri::command]
pub(crate) async fn attach_local_bus_bridge(
    app: AppHandle,
    virtual_bus_id: String,
    spec: project::BridgeSpec,
) -> Result<(), String> {
    crate::sampling::off_async_workers(move || {
        let state = app.state::<AppState>();
        let config = crate::connect_flow::config_for(&app, &spec.remote_address)?;
        state
            .local_buses
            .attach_bridge(&virtual_bus_id, &spec, &config)?;
        sys_info!(
            &app,
            "virtual-bus",
            "attached bridge {} on vbus {virtual_bus_id}",
            spec.name,
        );
        Ok(())
    })
    .await
}

/// Detach a bridge from a virtual bus.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn detach_local_bus_bridge(
    app: AppHandle,
    state: State<'_, AppState>,
    virtual_bus_id: String,
    name: String,
) -> Result<bool, String> {
    let removed = state.local_buses.detach_bridge(&virtual_bus_id, &name)?;
    if removed {
        sys_info!(
            &app,
            "virtual-bus",
            "detached bridge {name} from vbus {virtual_bus_id}",
        );
    }
    Ok(removed)
}

/// Snapshot of every virtual bus's installed bridge names — the
/// GUI's project panel uses it as a readout.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn list_local_bus_bridges(
    state: State<'_, AppState>,
    virtual_bus_id: String,
) -> Vec<String> {
    state.local_buses.bridge_names(&virtual_bus_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_then_drop_works() {
        let reg = LocalBusRegistry::default();
        reg.create("vbus", "Test", BusConfig::classic_500k())
            .unwrap();
        assert_eq!(reg.bus_ids(), vec!["vbus".to_string()]);
        assert!(reg.drop_bus("vbus"));
        assert!(reg.bus_ids().is_empty());
    }

    #[test]
    fn creating_the_same_vbus_twice_errors() {
        let reg = LocalBusRegistry::default();
        reg.create("vbus", "v", BusConfig::classic_500k()).unwrap();
        let err = reg
            .create("vbus", "v", BusConfig::classic_500k())
            .unwrap_err();
        assert!(err.contains("already exists"), "{err}");
    }

    #[test]
    fn attach_participant_returns_a_working_sink_source_pair() {
        let reg = LocalBusRegistry::default();
        reg.create("vbus", "v", BusConfig::classic_500k()).unwrap();
        let (sink_a, _source_a) = reg.attach_participant("vbus").unwrap();
        let (_sink_b, _source_b) = reg.attach_participant("vbus").unwrap();
        // The participants exist; dropping them detaches.
        drop(sink_a);
        assert!(reg.drop_bus("vbus"));
    }

    #[test]
    fn attach_participant_on_unknown_vbus_errors() {
        let reg = LocalBusRegistry::default();
        match reg.attach_participant("missing") {
            Ok(_) => panic!("expected error"),
            Err(err) => assert!(err.contains("no local virtual bus"), "{err}"),
        }
    }

    #[test]
    fn replay_creates_vbuses_without_touching_bindings() {
        let reg = LocalBusRegistry::default();
        let defs = vec![LocalVirtualBusDef {
            id: "vbus1".into(),
            name: "Bench".into(),
            bridges: vec![],
        }];
        let errs = replay(&reg, &defs, &|address| {
            Ok(ConnectConfig::plaintext(address))
        });
        assert!(errs.is_empty(), "unexpected errors: {errs:?}");
        assert_eq!(reg.bus_ids(), vec!["vbus1".to_string()]);
    }

    #[test]
    fn a_bridge_whose_connection_cannot_be_planned_is_reported_not_dialled() {
        // A bridge is a `cannet-client` session like any other, so it
        // goes through the host's trust decision for its server. When
        // that decision can't be produced the bridge is reported —
        // never dialled unprotected as a fallback.
        let reg = LocalBusRegistry::default();
        let defs = vec![LocalVirtualBusDef {
            id: "vbus1".into(),
            name: "Bench".into(),
            bridges: vec![BridgeSpec {
                remote_address: "bench.example.com:50051".into(),
                interface: "can0".into(),
                name: "uplink".into(),
            }],
        }];

        let errs = replay(&reg, &defs, &|_| Err("no trust decision yet".into()));

        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].contains("no trust decision yet"), "{errs:?}");
        assert!(
            reg.bridge_names("vbus1").is_empty(),
            "nothing may be attached when the connection could not be planned",
        );
    }

    #[test]
    fn a_saved_bridge_to_a_debug_vbus_factory_carries_frames_both_ways() {
        use cannet_core::{CanFrame, CanFrameSource, CanId, Direction, ParticipantEvent};
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let (addr_tx, addr_rx) = tokio::sync::oneshot::channel();
        runtime.spawn(cannet_server::serve_virtual_bus_ephemeral(
            cannet_core::BusConfig::classic_500k(),
            addr_tx,
        ));
        let address = runtime.block_on(addr_rx).unwrap().to_string();

        // The project's virtual bus as saved and reloaded: the bridge
        // names the remote factory and nothing else about it.
        let saved = serde_json::to_string(&vec![LocalVirtualBusDef {
            id: "vbus1".into(),
            name: "Bench".into(),
            bridges: vec![BridgeSpec {
                remote_address: address.clone(),
                interface: cannet_server::VIRTUAL_BUS_FACTORY_ID.into(),
                name: "uplink".into(),
            }],
        }])
        .unwrap();
        let defs: Vec<LocalVirtualBusDef> = serde_json::from_str(&saved).unwrap();
        let reg = LocalBusRegistry::default();
        let errs = replay(&reg, &defs, &|a| Ok(ConnectConfig::plaintext(a)));
        assert!(errs.is_empty(), "unexpected errors: {errs:?}");

        let (mut local_sink, mut local_source) = reg.attach_participant("vbus1").unwrap();
        let peer = cannet_client::connect_and_subscribe(
            &ConnectConfig::plaintext(&address),
            vec![Subscription::factory(
                cannet_server::VIRTUAL_BUS_FACTORY_ID,
                0,
            )],
        )
        .unwrap();
        let peer_id = peer.subscriptions()[0].effective_id().to_string();
        let (_peer_handle, mut peer_rx, peer_tx) = peer.into_parts();
        let frame = |id: u32| {
            CanFrame::classic(0, 0, CanId::standard(id).unwrap(), Direction::Tx, vec![7]).unwrap()
        };

        // Remote → local, through the bridge.
        peer_tx.transmit(&peer_id, &frame(0x321)).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let heard = loop {
            assert!(std::time::Instant::now() < deadline, "no frame within 5 s");
            match local_source.try_next().unwrap() {
                Some(ParticipantEvent::Frame { frame, .. }) => break frame,
                _ => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        };
        assert_eq!(heard.id.raw(), 0x321);

        // Local → remote, through the bridge.
        local_sink.submit_batch(vec![frame(0x654)]).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(Some(f)) = peer_rx.next_frame() {
                if tx.send(f).is_err() {
                    return;
                }
            }
        });
        let carried = loop {
            let f = rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("no frame within 5 s");
            // The peer's own transmit comes back as its echo first.
            if f.direction == Direction::Rx {
                break f;
            }
        };
        assert_eq!(carried.id.raw(), 0x654);
    }
}
