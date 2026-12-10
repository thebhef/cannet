//! gRPC client for the cannet wire protocol.
//!
//! The crate adapts the `cannet-wire` gRPC service into the
//! [`cannet_core::CanFrameSource`] trait the rest of the analyzer is
//! built around — so the GUI's existing trace pipeline can consume a
//! remote server with no changes other than swapping the source.
//!
//! ## Surface
//!
//! - [`ConnectConfig`]: which server to reach and how the connection is
//!   protected — plaintext for a loopback server, or TLS pinned to the
//!   server's certificate fingerprint plus a bearer token for a routable
//!   one (ADR 0041). Every entry point below takes one.
//! - [`list_interfaces`]: async one-shot RPC. Connects, calls
//!   `ListInterfaces`, disconnects. The GUI uses this to populate its
//!   connection panel.
//! - [`connect_and_subscribe`]: sync constructor for a long-lived
//!   session. Spawns a dedicated worker thread that owns its own
//!   single-thread tokio runtime, opens `Session`, subscribes to the
//!   requested interfaces, and pumps incoming `FrameBatch` envelopes
//!   into a sync mpsc queue.
//! - [`RemoteCanFrameSource`]: implements [`CanFrameSource`]. Calls to
//!   [`RemoteCanFrameSource::next_frame`] block on the queue, returning
//!   `Ok(Some(_))` for each frame, `Ok(None)` when the session ends
//!   cleanly, and `Err(_)` if the server reports an in-band error or
//!   the gRPC stream itself fails.
//!
//! - [`clock`]: how far the server's wall clock is from ours. Every
//!   session measures it at start-up, tracks it on a cadence, and
//!   **corrects the frames it delivers by it** — so a `CanFrame` that
//!   leaves this crate is stamped on the local host's clock whatever
//!   the server's was doing. The measurement, and the correction
//!   actually in force, are published on [`FrameReceiver::clock`]. A
//!   round whose best round-trip delay cannot be trusted, or a reply
//!   that answers an earlier round than the one open now, is discarded
//!   rather than applied (ADR 0060 rule 8).
//! - [`controller`] / [`FrameReceiver::controllers`]: per-interface
//!   ISO 11898-1 fault-confinement state and error counters, as the
//!   peer's `InterfaceState` reports them, heartbeat timestamp
//!   included so staleness is visible rather than silent.
//! - [`episodes`] / [`FrameReceiver::episodes`]: per-interface
//!   bus-error episodes, as the peer's sidecar reports them (ADR 0060
//!   rule 1) — a bus fault is an event with a start, an end and
//!   counts, not a row per error frame.
//! - [`rejections`] / [`FrameReceiver::rejections`] and
//!   [`FrameReceiver::tx_refusals`]: what the peer said about frames it
//!   would not carry. The old per-frame path stays live for a peer that
//!   predates ADR 0060's summarised `TxRefusals`.
//! - [`dropped_frames`] / [`FrameReceiver::dropped_frames`]: spans of
//!   frames the peer's bounded data lane evicted (ADR 0060 rule 3),
//!   drained by whoever turns them into a durable record.
//!
//! Dropping the source aborts the worker thread's runtime, which cancels
//! the gRPC stream and closes the connection.
//!
//! ## Design choices
//!
//! - **Worker thread, not nested runtime.** The Tauri host already runs
//!   a tokio runtime; creating another from inside it would panic. A
//!   dedicated OS thread with its own current-thread runtime side-steps
//!   that, and gives the client a clean place to live without
//!   borrowing the host's executor.
//! - **`interface_id → channel` mapping is the caller's.** The wire
//!   addresses interfaces by string (`"blf:0"`); `CanFrame` carries a
//!   numeric `channel: u8`. Callers tell the client which wire id they
//!   want surfaced as which channel via [`Subscription`]. Any
//!   `FrameBatch` for an unsubscribed `interface_id` is dropped.
//! - **Factory subscribes (virtual-bus, ADR 0021).** A `Subscription`
//!   with `allocates: true` is a request against a virtual-bus
//!   factory id. The server responds with an `InterfaceAllocated`
//!   envelope naming the freshly-allocated participant id, matched to
//!   its subscription by the request id every `Subscribe` carries (or
//!   by send order, from a server that echoes none); the
//!   client waits for that envelope before signalling readiness, maps
//!   the allocated id onto the subscription's `channel`, and surfaces
//!   the resolved id through [`ResolvedSubscription::allocated_id`]
//!   so the caller can transmit against it.
//! - **`ServerInfo` is asked first, on every connection.** The wire's
//!   compatibility rule is the protobuf package major (ADR 0059), so
//!   before any real RPC this crate asks the server which packages it
//!   serves and refuses — terminally — when
//!   [`cannet_wire::PROTOCOL_PACKAGE`] is not among them. It is one
//!   unary call on the channel that was going to be dialled anyway, it
//!   carries no credential, and it is what turns "an incompatible
//!   server looks like a flapping one" into a sentence naming both
//!   sides. An `UNIMPLEMENTED` on any call is read the same way.
//! - **The clock probe never gates anything.** It runs alongside the
//!   frame stream on the same session, so readiness is signalled at the
//!   speed of the subscribes and a peer that does not answer costs a
//!   status of `Unsupported` and nothing else. Waiting on a clock
//!   before delivering frames would trade a definite small error for
//!   an indefinite stall.

pub mod clock;
pub mod controller;
pub mod dropped_frames;
pub mod episodes;
pub mod ingest;
pub mod rejections;
pub mod tls;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cannet_core::{CanFrame, CanFrameSource};
use cannet_wire::info::cannet_info_client::CannetInfoClient;
use cannet_wire::info::ServerInfoRequest;
use cannet_wire::proto::{
    cannet_server_client::CannetServerClient, envelope::Body, ClockProbe, ConfigureBus, Envelope,
    FrameBatch, ListInterfacesRequest, Subscribe, WatchInterfacesRequest,
};
use cannet_wire::{frame_to_proto, proto_to_frame, ProtoConversionError, PROTOCOL_PACKAGE};
use tokio::sync::mpsc as tokio_mpsc;
use tokio::sync::oneshot;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;
use tonic::transport::{Channel, Endpoint};

use crate::clock::{ClockSample, OffsetSlew, RoundOutcome, SessionClock};
use crate::controller::ControllerStates;
use crate::dropped_frames::FramesDropped;
use crate::episodes::BusErrorEpisodes;
use crate::ingest::IngestStats;
use crate::tls::{CertPin, ObservedPin};

/// Outgoing-envelope channel depth for the per-session request stream.
/// Subscribes are bursty at startup; this gives them room without
/// blocking the worker thread before the stream is up.
const REQUEST_CHANNEL_DEPTH: usize = 16;

/// How many clock probes a session sends at start-up. Minimum-delay
/// selection needs several exchanges to choose between, and each one
/// costs two small envelopes — but the marginal value of a fifth is
/// low next to the extra window it keeps open.
const CLOCK_PROBE_COUNT: usize = 4;

/// Spacing between probes. Far enough apart that a single transient
/// queue does not distort every exchange, close enough that the whole
/// burst is over long before a user notices a session existing.
const CLOCK_PROBE_SPACING: Duration = Duration::from_millis(20);

/// How long the session waits for probe replies before concluding.
///
/// Generous, because nothing waits on it: the probe runs alongside the
/// frame stream and readiness is signalled without it, so the only
/// thing this budget buys is a chance for a slow link to answer before
/// its server is written off as not supporting the exchange.
const CLOCK_PROBE_DEADLINE: Duration = Duration::from_secs(2);

/// How long a session waits between probe rounds.
///
/// One measurement at session start would go stale: both hosts may be
/// running NTP or PTP and disciplining their clocks independently while
/// the session is open, so the distance between them moves. Re-probing
/// tracks it.
///
/// 30 s is the fast end of a deliberately narrow range. Cost is not
/// what bounds it — a round is four envelope pairs of two timestamps
/// each, so under a tenth of a frame's worth of traffic per second —
/// what bounds it is that the correction only moves at
/// `clock::SLEW_RATE_NS_PER_S`. A round every 30 s gives the slew 150 ms
/// of authority between measurements, against a worst case of ~30 ms of
/// genuine drift over that interval; the applied offset therefore
/// converges between rounds rather than permanently trailing the
/// measurement.
const CLOCK_REPROBE_INTERVAL: Duration = Duration::from_secs(30);

/// Wall-clock nanoseconds since the Unix epoch — the clock the wire's
/// timestamps are on, and therefore the one whose distance from the
/// server's is worth measuring.
fn wall_clock_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// How a connection to one server is protected — the argument every
/// entry point in this crate takes in place of a bare address.
///
/// A cannet server is either unprotected (the loopback default: no TLS,
/// no credential) or protected by both halves of ADR 0041 at once —
/// TLS pinned to the server's certificate fingerprint, and a bearer
/// token presented on every RPC. The constructors are the whole of the
/// permitted combinations, so the two rules that matter cannot be
/// expressed wrongly:
///
/// - **A credential never rides an unencrypted channel.** Only
///   [`ConnectConfig::pinned_with_token`] carries a token, and it always
///   pins.
/// - **A pinned server is never dialled over `http://`.** The scheme
///   follows the protection; an address that spells out a contradicting
///   one is [`ConnectionError::InsecureScheme`] before any packet is
///   sent.
#[derive(Debug, Clone)]
pub struct ConnectConfig {
    /// `host:port`, optionally with an explicit scheme.
    address: String,
    trust: Trust,
}

/// The transport half of a [`ConnectConfig`].
#[derive(Clone)]
enum Trust {
    /// No TLS and no credential — the loopback default, and what every
    /// in-process and sidecar server speaks.
    Plaintext,
    /// TLS verified by certificate fingerprint. `pin` is `None` for a
    /// trust-on-first-use probe, which by construction refuses the
    /// handshake and reports what it saw.
    Pinned {
        pin: Option<CertPin>,
        token: Option<String>,
    },
}

/// Redacts the token, which the derived impl printed in full. The pin
/// is public material and stays legible; the credential is not, and
/// `ConnectConfig` is a public type, so a consumer's `debug!(?config)`
/// would otherwise write a bearer token into their log with no warning.
/// The server keeps `Debug` off `AccessToken` for the same reason —
/// the guarantee has to live at the type, not in every call site's
/// memory.
impl std::fmt::Debug for Trust {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Plaintext => f.write_str("Plaintext"),
            Self::Pinned { pin, token } => f
                .debug_struct("Pinned")
                .field("pin", pin)
                .field("token", &token.as_ref().map(|_| "<redacted>"))
                .finish(),
        }
    }
}

impl ConnectConfig {
    /// The unprotected path: plaintext HTTP/2, no credential.
    ///
    /// This is what a loopback server — the GUI's own sidecar, a
    /// `--bind 127.0.0.1` proxy, an in-process test server — is reached
    /// with. A server that is not on loopback auto-enables TLS and a
    /// token instead, unless it was started with `--no-tls`.
    #[must_use]
    pub fn plaintext(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            trust: Trust::Plaintext,
        }
    }

    /// TLS against a server whose certificate fingerprint is already
    /// known, with no credential. Useful for a client that has pinned
    /// the fingerprint but has not been given a token yet.
    #[must_use]
    pub fn pinned(address: impl Into<String>, pin: CertPin) -> Self {
        Self {
            address: address.into(),
            trust: Trust::Pinned {
                pin: Some(pin),
                token: None,
            },
        }
    }

    /// The fully protected path: TLS pinned to `pin`, and `token`
    /// presented as an RFC 6750 `authorization: Bearer` credential on
    /// every RPC.
    #[must_use]
    pub fn pinned_with_token(
        address: impl Into<String>,
        pin: CertPin,
        token: impl Into<String>,
    ) -> Self {
        Self {
            address: address.into(),
            trust: Trust::Pinned {
                pin: Some(pin),
                token: Some(token.into()),
            },
        }
    }

    /// A trust-on-first-use probe: complete enough of a TLS handshake to
    /// see the server's certificate, then refuse it.
    ///
    /// Nothing is pinned, so the connection *always* fails with
    /// [`ConnectionError::PinMismatch`] carrying `expected: None` and
    /// the fingerprint the server presented — the value a first-connect
    /// dialog asks the user to accept. No RPC is made and no credential
    /// is sent, because the handshake never completes.
    #[must_use]
    pub fn unpinned(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            trust: Trust::Pinned {
                pin: None,
                token: None,
            },
        }
    }

    /// The address as given, without any scheme this crate added.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The bearer token to present, if this connection carries one.
    fn token(&self) -> Option<&str> {
        match &self.trust {
            Trust::Plaintext => None,
            Trust::Pinned { token, .. } => token.as_deref(),
        }
    }

    /// The endpoint to dial, after checking the address against how this
    /// connection is protected.
    ///
    /// A pinned connection whose address spells out `http://` is refused
    /// here — before a socket is opened, let alone a credential sent —
    /// rather than silently upgraded, because an address the user
    /// believes is plaintext and a connection that is not is exactly the
    /// confusion ADR 0041 exists to remove.
    ///
    /// The URI itself is always `http://`, even when the connection is
    /// TLS: [`tls::pinned_connector`] explains why tonic requires that
    /// of a hand-supplied connector.
    fn endpoint(&self) -> Result<Endpoint, ConnectionError> {
        let (scheme, authority) = match self.address.split_once("://") {
            Some((scheme, rest)) => (Some(scheme), rest),
            None => (None, self.address.as_str()),
        };
        if let (Some(scheme), Trust::Pinned { .. }) = (scheme, &self.trust) {
            if !scheme.eq_ignore_ascii_case("https") {
                return Err(ConnectionError::InsecureScheme {
                    address: self.address.clone(),
                });
            }
        }
        Endpoint::from_shared(format!("http://{authority}"))
            .map_err(|e| ConnectionError::Connect(e.to_string()))
    }

    /// Dial the server, terminating TLS against the pin when there is
    /// one.
    ///
    /// A refused handshake reaches this function as an opaque transport
    /// error with nothing certificate-shaped left in it, so the verifier
    /// publishes what it saw through a side channel that is read here
    /// and turned into [`ConnectionError::PinMismatch`].
    async fn connect(&self) -> Result<Channel, ConnectionError> {
        let endpoint = self.endpoint()?;
        match self.trust {
            Trust::Plaintext => endpoint
                .connect()
                .await
                .map_err(|e| ConnectionError::Connect(connect_detail(&e))),
            Trust::Pinned { pin, .. } => {
                let observed: ObservedPin = Arc::new(Mutex::new(None));
                let connector = tls::pinned_connector(pin, observed.clone());
                match endpoint.connect_with_connector(connector).await {
                    Ok(channel) => Ok(channel),
                    Err(e) => {
                        let seen = observed.lock().ok().and_then(|slot| *slot);
                        Err(match seen {
                            Some(observation) => ConnectionError::PinMismatch {
                                expected: observation.expected.map(|p| p.to_string()),
                                observed: observation.observed.to_string(),
                            },
                            None => ConnectionError::Connect(connect_detail(&e)),
                        })
                    }
                }
            }
        }
    }

    /// A gRPC client over a freshly dialled channel, with this
    /// connection's credential attached to every request it makes —
    /// and not before the server has said it speaks this client's
    /// protocol major.
    ///
    /// Every entry point in this crate goes through here, which is what
    /// makes "ask `ServerInfo` first" true of the crate rather than of
    /// three call sites that each have to remember.
    async fn client(
        &self,
    ) -> Result<
        CannetServerClient<
            tonic::service::interceptor::InterceptedService<Channel, BearerCredential>,
        >,
        ConnectionError,
    > {
        let channel = self.connect().await?;
        check_protocol(&channel).await?;
        Ok(CannetServerClient::with_interceptor(
            channel,
            BearerCredential::new(self.token())?,
        ))
    }
}

/// A transport error with its causes: tonic's own `Display` is only
/// "transport error", which cannot tell a refused connection from a
/// timeout or a blocked route.
fn connect_detail(error: &tonic::transport::Error) -> String {
    let mut detail = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        detail.push_str(": ");
        detail.push_str(&cause.to_string());
        source = cause.source();
    }
    detail
}

/// Refuse `channel` unless the server serves [`PROTOCOL_PACKAGE`]
/// (ADR 0059).
///
/// `ServerInfo` is unauthenticated and lives in its own unversioned
/// package, so this answers before a credential is presented and keeps
/// answering on a server that has moved on to a later major. The
/// refusal is terminal: a running server does not grow a package
/// because a client asked twice.
///
/// `UNAUTHENTICATED` here cannot be about the user's token, because this
/// call does not carry one: it is a server from before `ServerInfo`
/// existed, whose gate covers every RPC, and it is reported as that.
async fn check_protocol(channel: &Channel) -> Result<(), ConnectionError> {
    let served = CannetInfoClient::new(channel.clone())
        .server_info(ServerInfoRequest {})
        .await
        .map_err(|status| match status.code() {
            tonic::Code::Unauthenticated => ConnectionError::Unimplemented(
                "ServerInfo, which it refuses without a token: the server is older than \
                 this client, so update it"
                    .into(),
            ),
            _ => ConnectionError::from(status),
        })?
        .into_inner()
        .packages;
    if served.iter().any(|package| package == PROTOCOL_PACKAGE) {
        return Ok(());
    }
    Err(ConnectionError::IncompatibleProtocol { served })
}

/// Attaches the connection's bearer token to every outgoing request.
///
/// Built once per connection rather than per call: the credential gates
/// *every* RPC on the server (ADR 0041), so anything that forgets it is
/// simply refused, and the only way not to forget is to not have the
/// choice at the call site.
#[derive(Clone)]
pub struct BearerCredential(Option<tonic::metadata::MetadataValue<tonic::metadata::Ascii>>);

impl BearerCredential {
    fn new(token: Option<&str>) -> Result<Self, ConnectionError> {
        let Some(token) = token else {
            return Ok(Self(None));
        };
        // The server mints a five-word passphrase, but an operator can
        // supply any value with `--token`, and
        // metadata is ASCII-only. A value that cannot be sent is a
        // configuration error, not something to discover as a rejection.
        let value = format!("Bearer {token}")
            .parse()
            .map_err(|_| ConnectionError::InvalidToken)?;
        Ok(Self(Some(value)))
    }
}

impl tonic::service::Interceptor for BearerCredential {
    fn call(
        &mut self,
        mut request: tonic::Request<()>,
    ) -> Result<tonic::Request<()>, tonic::Status> {
        if let Some(value) = &self.0 {
            request
                .metadata_mut()
                .insert("authorization", value.clone());
        }
        Ok(request)
    }
}

/// Hardware configuration the caller wants applied to an interface
/// *before* the corresponding [`Subscription`] is sent. The server
/// receives a `ConfigureBus` envelope ahead of the `Subscribe`, so
/// the underlying controller opens at the requested rate / mode the
/// first time around — no close+reopen window where frames could be
/// lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreSubscribeConfig {
    /// Nominal (arbitration-phase) bitrate in bits/s.
    pub speed_bps: u64,
    /// Whether the interface should be opened in CAN-FD mode.
    pub fd_enabled: bool,
    /// FD data-phase bitrate in bits/s (only meaningful when
    /// `fd_enabled`). `0` means "same as `speed_bps`".
    pub fd_data_speed_bps: u64,
}

/// One entry in a [`connect_and_subscribe`] subscription request.
#[derive(Debug, Clone)]
pub struct Subscription {
    /// Wire interface to subscribe to (matches `Interface::id` from
    /// [`list_interfaces`]).
    pub interface_id: String,
    /// `CanFrame::channel` to attach to frames received on this
    /// interface. The caller picks the mapping; the wire only carries
    /// `interface_id`.
    pub channel: u8,
    /// Whether to expect an `InterfaceAllocated` envelope in
    /// response. Set this when subscribing to a virtual-bus factory
    /// id (ADR 0021); the worker thread blocks readiness until the
    /// allocated id arrives and surfaces it via the resolved
    /// subscriptions on [`RemoteCanFrameSource`].
    pub allocates: bool,
    /// Optional `ConfigureBus` to send before this subscribe. Lets
    /// hardware-server interfaces (PCAN, Vector, Kvaser via the
    /// python-can sidecar) open at the project-configured rate / FD
    /// mode from the start; non-sidecar servers (BLF replay, virtual
    /// bus) accept the envelope and ignore it.
    pub config: Option<PreSubscribeConfig>,
    /// At most this many error frames of each bus-error episode reach
    /// this session as frames; the server counts every one in the
    /// episode (ADR 0060). `None` means the server's default (16).
    pub max_error_frames_per_episode: Option<u32>,
}

impl Subscription {
    /// Construct an ordinary (non-factory) subscription.
    #[must_use]
    pub fn new(interface_id: impl Into<String>, channel: u8) -> Self {
        Self {
            interface_id: interface_id.into(),
            channel,
            allocates: false,
            config: None,
            max_error_frames_per_episode: None,
        }
    }

    /// The subscription a listed interface calls for: a factory
    /// subscription when the server lists it as one, an ordinary one
    /// otherwise.
    #[must_use]
    pub fn for_interface(interface: &Interface, channel: u8) -> Self {
        if interface.is_factory {
            Self::factory(interface.id.clone(), channel)
        } else {
            Self::new(interface.id.clone(), channel)
        }
    }

    /// Construct a virtual-bus factory subscription (ADR 0021).
    #[must_use]
    pub fn factory(interface_id: impl Into<String>, channel: u8) -> Self {
        Self {
            interface_id: interface_id.into(),
            channel,
            allocates: true,
            config: None,
            max_error_frames_per_episode: None,
        }
    }

    /// Attach a pre-subscribe hardware configuration. The server
    /// receives a `ConfigureBus` envelope ahead of the corresponding
    /// `Subscribe`, so the underlying controller opens at the
    /// requested settings the first time round.
    #[must_use]
    pub fn with_config(mut self, config: PreSubscribeConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Cap the error frames of each bus-error episode this session
    /// receives (ADR 0060); unset is the server's default (16).
    #[must_use]
    pub fn with_max_error_frames_per_episode(mut self, cap: u32) -> Self {
        self.max_error_frames_per_episode = Some(cap);
        self
    }
}

/// The `Subscribe` that opens `sub`, numbered `request_id` so the
/// `Error` or `InterfaceAllocated` that answers it can be matched.
fn subscribe_envelope(sub: &Subscription, request_id: u64) -> Envelope {
    Envelope {
        request_id,
        body: Some(Body::Subscribe(Subscribe {
            interface_id: sub.interface_id.clone(),
            max_error_frames_per_episode: sub.max_error_frames_per_episode,
        })),
    }
}

/// The request id of the `index`-th subscription's `Subscribe`.
fn subscribe_request_id(index: usize) -> u64 {
    u64::try_from(index).map_or(u64::MAX, |i| i.saturating_add(1))
}

/// Which pending factory subscribe (an index into the subscriptions) an
/// `InterfaceAllocated` answers: the one whose `Subscribe` carried its
/// `request_id`, or the oldest when the server echoes none (0).
fn take_allocation(
    pending: &mut std::collections::VecDeque<usize>,
    request_id: u64,
) -> Option<usize> {
    if request_id == 0 {
        return pending.pop_front();
    }
    let at = pending
        .iter()
        .position(|&i| subscribe_request_id(i) == request_id)?;
    pending.remove(at)
}

/// The channel a received batch belongs to. A batch delivered to a
/// factory participant names that participant in `recipient_id` (its
/// `interface_id` is the sender); any other batch is addressed by its
/// `interface_id`. `routes` maps each id this session subscribed under
/// — requested or allocated — to its channel. Ids are compared whole,
/// never parsed.
fn channel_for_batch(
    routes: &std::collections::HashMap<String, u8>,
    batch: &FrameBatch,
) -> Option<u8> {
    let addressed_to = if batch.recipient_id.is_empty() {
        &batch.interface_id
    } else {
        &batch.recipient_id
    };
    routes.get(addressed_to).copied()
}

/// A subscription as the server resolved it.
///
/// For ordinary subscribes `allocated_id` is `None` and
/// [`Self::effective_id`] returns the requested id. For factory
/// subscribes against a virtual-bus server, `allocated_id` holds the
/// participant id the server allocated, and
/// [`Self::effective_id`] returns that — the id the caller must use
/// when transmitting.
#[derive(Debug, Clone)]
pub struct ResolvedSubscription {
    /// The interface id the caller passed to [`connect_and_subscribe`].
    pub requested_id: String,
    /// The channel the caller asked frames to be tagged with.
    pub channel: u8,
    /// `Some(id)` when the server returned an `InterfaceAllocated`
    /// naming this subscription's participant; `None` otherwise.
    pub allocated_id: Option<String>,
}

impl ResolvedSubscription {
    /// The wire id frames on this subscription arrive with and
    /// transmits must be addressed to. The allocated id when present,
    /// otherwise the requested id.
    #[must_use]
    pub fn effective_id(&self) -> &str {
        self.allocated_id
            .as_deref()
            .unwrap_or(self.requested_id.as_str())
    }
}

/// One CAN interface the server exposes. Mirrors
/// `cannet_wire::proto::Interface` so callers don't have to depend on
/// the generated proto types directly.
///
/// The four identity fields are what the peer's own driver said about
/// the hardware behind the interface, and every one of them is
/// `Option` because **absent is an answer**: each backend exposes a
/// different subset and some expose none at all. A caller renders what
/// is there and nothing where it is not — a readout that substitutes a
/// placeholder for a firmware version it never read is worse than one
/// that admits it does not know.
#[derive(Debug, Clone)]
pub struct Interface {
    pub id: String,
    pub display_name: String,
    pub fd_capable: bool,
    /// The driver stack the peer enumerated this interface through
    /// (`PCAN-Basic`, `Vector XL Driver Library`). A fact about the
    /// peer's own path to the device rather than a device readback,
    /// which is why it can be present where the other three are not.
    pub driver_name: Option<String>,
    /// Version of that driver stack, as the driver itself reports it.
    pub driver_version: Option<String>,
    /// Version of the firmware on the device, where the driver exposes
    /// one.
    pub firmware_version: Option<String>,
    /// Hardware serial of the device, where the driver exposes one.
    pub serial_number: Option<String>,
    /// Whether the interface is a factory (`INTERFACE_ROLE_FACTORY`):
    /// each subscribe allocates a participant on a shared bus (ADR
    /// 0021). Otherwise it is a channel.
    pub is_factory: bool,
}

impl From<cannet_wire::proto::Interface> for Interface {
    fn from(p: cannet_wire::proto::Interface) -> Self {
        let is_factory = p.role() == cannet_wire::proto::InterfaceRole::Factory;
        Self {
            id: p.id,
            display_name: p.display_name,
            fd_capable: p.fd_capable,
            // An empty string is not a value: a peer that sent one
            // read nothing, and it must not reach a readout as a
            // present-but-blank field.
            driver_name: p.driver_name.filter(|s| !s.is_empty()),
            driver_version: p.driver_version.filter(|s| !s.is_empty()),
            firmware_version: p.firmware_version.filter(|s| !s.is_empty()),
            serial_number: p.serial_number.filter(|s| !s.is_empty()),
            is_factory,
        }
    }
}

/// One-shot connect + `ListInterfaces`. The transport is closed before
/// the function returns.
pub async fn list_interfaces(config: &ConnectConfig) -> Result<Vec<Interface>, ConnectionError> {
    let response = config
        .client()
        .await?
        .list_interfaces(ListInterfacesRequest {})
        .await
        .map_err(ConnectionError::from)?;
    Ok(response
        .into_inner()
        .interfaces
        .into_iter()
        .map(Interface::from)
        .collect())
}

/// Long-lived subscription to a server's interface set (ADR 0016).
/// Connects, opens `WatchInterfaces`, and returns the streaming
/// response. Each message yielded by the stream is a fresh complete
/// snapshot — there's no diff format — so the consumer just replaces
/// its cache and re-renders.
///
/// The transport stays open for the lifetime of the returned stream;
/// dropping the stream ends the subscription. Reconnect-on-disconnect
/// is the caller's job — for the GUI host that's the subscription
/// manager in `sidecar.rs` (and the analogous remote manager).
pub async fn watch_interfaces(
    config: &ConnectConfig,
) -> Result<InterfaceWatchStream, ConnectionError> {
    let response = config
        .client()
        .await?
        .watch_interfaces(WatchInterfacesRequest {})
        .await
        .map_err(ConnectionError::from)?;
    Ok(InterfaceWatchStream {
        inner: response.into_inner(),
    })
}

/// Streaming response from [`watch_interfaces`]. Always yields one
/// snapshot on initial subscribe; whether further snapshots are pushed
/// as the server's view changes is the server's choice — clients must
/// not assume every change is pushed (re-subscribe or poll
/// `list_interfaces` for a guaranteed-fresh view).
pub struct InterfaceWatchStream {
    inner: tonic::Streaming<cannet_wire::proto::InterfaceList>,
}

impl InterfaceWatchStream {
    /// Wait for the next snapshot. Returns:
    ///
    /// - `Ok(Some(interfaces))` for each pushed snapshot.
    /// - `Ok(None)` once the server closes the stream cleanly.
    /// - `Err(_)` on transport failure.
    pub async fn next(&mut self) -> Result<Option<Vec<Interface>>, ConnectionError> {
        match self.inner.message().await {
            Ok(Some(list)) => Ok(Some(
                list.interfaces.into_iter().map(Interface::from).collect(),
            )),
            Ok(None) => Ok(None),
            Err(s) => Err(ConnectionError::from(s)),
        }
    }
}

/// Open a long-lived `Session` against `address`, subscribe to every
/// entry in `subscriptions`, and return a sync [`CanFrameSource`]
/// backed by the resulting frame stream.
///
/// Blocks the calling thread until the session is established or the
/// initial connect fails. After this function returns successfully,
/// frames flow into the source in the background; subscription failures
/// (e.g. unknown interface ids) surface on a subsequent
/// [`RemoteCanFrameSource::next_frame`] call.
pub fn connect_and_subscribe(
    config: &ConnectConfig,
    subscriptions: Vec<Subscription>,
) -> Result<RemoteCanFrameSource, ConnectionError> {
    let config = config.clone();
    let (frame_tx, frame_rx) = mpsc::channel::<Result<CanFrame, ConnectionError>>();
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<SessionReady, ConnectionError>>(1);
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let ingest = IngestStats::new();
    let worker_ingest = ingest.clone();

    let thread = thread::Builder::new()
        .name("cannet-client".into())
        .spawn(move || {
            // Nothing is ever sent on `done_tx`; it exists so that its
            // drop — which happens only once the worker has returned and
            // its runtime is gone — wakes
            // `SessionHandle::shutdown_timeout`.
            let _done = done_tx;
            run_worker(
                &config,
                subscriptions,
                frame_tx,
                &worker_ingest,
                ready_tx,
                shutdown_rx,
            );
        })
        .map_err(|e| ConnectionError::Thread(e.to_string()))?;

    match ready_rx.recv() {
        Ok(Ok(ready)) => Ok(RemoteCanFrameSource {
            receiver: FrameReceiver {
                rx: frame_rx,
                subscriptions: ready.resolved,
                clock: ready.clock,
                controllers: ready.controllers,
                rejections: ready.rejections,
                episodes: ready.episodes,
                tx_refusals: ready.tx_refusals,
                dropped_frames: ready.dropped_frames,
                ingest,
            },
            handle: SessionHandle {
                shutdown_tx: Some(shutdown_tx),
                done_rx,
                _thread: thread,
            },
            transmitter: SessionTransmitter {
                req_tx: ready.req_tx,
            },
        }),
        Ok(Err(e)) => Err(e),
        Err(_) => Err(ConnectionError::Thread(
            "client worker thread exited before signalling readiness".into(),
        )),
    }
}

/// What the worker thread hands back to [`connect_and_subscribe`] when
/// the session is fully established (every subscribe sent, every
/// expected `InterfaceAllocated` received).
struct SessionReady {
    req_tx: tokio_mpsc::Sender<Envelope>,
    resolved: Vec<ResolvedSubscription>,
    /// Handed over already, though the probe it reports on is usually
    /// still in flight: readiness must not wait on the clock, and the
    /// caller reads the answer whenever it wants one.
    clock: SessionClock,
    /// Per-interface controller state, filled in by the worker as
    /// `InterfaceState` envelopes arrive. Empty at readiness for a peer
    /// that has not reported yet -- which is not the same as healthy, so
    /// a reader gets `None` rather than "error-active".
    controllers: ControllerStates,
    /// Per-frame server errors, tallied by the worker as `Error`
    /// envelopes with a per-frame code arrive.
    rejections: rejections::PerFrameErrors,
    /// Per-interface bus-error episodes, filled in as `BusErrorEpisode`
    /// envelopes arrive (ADR 0060 rule 1).
    episodes: BusErrorEpisodes,
    /// Per-(interface, reason) refused-transmit tallies, filled in as
    /// `TxRefusals` envelopes arrive (ADR 0060 rule 4).
    tx_refusals: rejections::TxRefusals,
    /// Per-interface dropped-frame spans, filled in as `FramesDropped`
    /// envelopes arrive (ADR 0060 rule 3).
    dropped_frames: FramesDropped,
}

/// The combined receive + shutdown handle returned by
/// [`connect_and_subscribe`].
///
/// Convenient when one piece of code owns the whole session — it
/// implements [`CanFrameSource`] directly. When the receive side and
/// shutdown side need to live in different threads (e.g. a pump
/// thread drains frames while a control surface decides when to
/// disconnect), use [`Self::into_parts`] to split them. Dropping the
/// [`SessionHandle`] from the control thread signals the worker to
/// exit, and the [`FrameReceiver`] in the pump thread observes
/// end-of-stream on its next [`CanFrameSource::next_frame`] call.
pub struct RemoteCanFrameSource {
    receiver: FrameReceiver,
    handle: SessionHandle,
    transmitter: SessionTransmitter,
}

impl RemoteCanFrameSource {
    /// The subscriptions this session was opened with — including
    /// the allocated id assigned by the server for any factory
    /// subscribe (`Subscription::allocates`).
    #[must_use]
    pub fn subscriptions(&self) -> &[ResolvedSubscription] {
        self.receiver.subscriptions()
    }

    /// This session's clock measurement — how far the server's wall
    /// clock is from ours. See [`FrameReceiver::clock`].
    #[must_use]
    pub fn clock(&self) -> &SessionClock {
        self.receiver.clock()
    }

    /// Controller state per interface. See
    /// [`FrameReceiver::controllers`].
    #[must_use]
    pub fn controllers(&self) -> &ControllerStates {
        self.receiver.controllers()
    }

    /// Per-frame errors the peer reported. See
    /// [`FrameReceiver::rejections`].
    #[must_use]
    pub fn rejections(&self) -> &rejections::PerFrameErrors {
        self.receiver.rejections()
    }

    /// Bus-error episodes the peer reported. See
    /// [`FrameReceiver::episodes`].
    #[must_use]
    pub fn episodes(&self) -> &BusErrorEpisodes {
        self.receiver.episodes()
    }

    /// Refused-transmit summaries the peer reported. See
    /// [`FrameReceiver::tx_refusals`].
    #[must_use]
    pub fn tx_refusals(&self) -> &rejections::TxRefusals {
        self.receiver.tx_refusals()
    }

    /// Dropped-frame spans the peer reported. See
    /// [`FrameReceiver::dropped_frames`].
    #[must_use]
    pub fn dropped_frames(&self) -> &FramesDropped {
        self.receiver.dropped_frames()
    }

    /// Split into the shutdown handle, the receive half, and the
    /// transmit half. Drop the [`SessionHandle`] to disconnect; the
    /// [`FrameReceiver`] will observe end-of-stream on its next
    /// [`CanFrameSource::next_frame`] call. The [`SessionTransmitter`]
    /// is what a transmit panel uses to push frames onto the wire.
    #[must_use]
    pub fn into_parts(self) -> (SessionHandle, FrameReceiver, SessionTransmitter) {
        let Self {
            receiver,
            handle,
            transmitter,
        } = self;
        (handle, receiver, transmitter)
    }
}

impl CanFrameSource for RemoteCanFrameSource {
    type Error = ConnectionError;

    fn next_frame(&mut self) -> Result<Option<CanFrame>, Self::Error> {
        self.receiver.next_frame()
    }
}

/// Receive half of a remote session. Implements [`CanFrameSource`]
/// blockingly: `Ok(Some(frame))` per delivered frame, `Ok(None)` once
/// the worker exits (cleanly or via [`SessionHandle`] drop), `Err(_)`
/// for a fatal in-band server error or transport failure. Per-frame
/// server errors (`TX_REJECTED`, `NOT_SUBSCRIBED`, `NO_ACKNOWLEDGER`)
/// are logged via `tracing` and do not interrupt the stream — see
/// `is_per_frame_error_code`.
pub struct FrameReceiver {
    rx: mpsc::Receiver<Result<CanFrame, ConnectionError>>,
    subscriptions: Vec<ResolvedSubscription>,
    clock: SessionClock,
    controllers: ControllerStates,
    rejections: rejections::PerFrameErrors,
    episodes: BusErrorEpisodes,
    tx_refusals: rejections::TxRefusals,
    dropped_frames: FramesDropped,
    ingest: IngestStats,
}

impl FrameReceiver {
    /// The subscriptions this session was opened with — including
    /// any server-allocated id (see [`ResolvedSubscription`]).
    #[must_use]
    pub fn subscriptions(&self) -> &[ResolvedSubscription] {
        &self.subscriptions
    }

    /// How far this server's wall clock is from ours, tracked for the
    /// life of the session (see [`crate::clock`]).
    ///
    /// The frames this receiver yields **have already been corrected**
    /// by [`SessionClock::applied_offset_ns`]: their `timestamp_ns` is
    /// on the local host's clock, not the server's. That is the whole
    /// point of measuring, and doing it here — rather than anywhere
    /// downstream — is what keeps a corrected source just a source
    /// (ADR 0046).
    ///
    /// What this accessor is for is *reporting*: the measured offset,
    /// its error bound, what it was when the session opened, and how
    /// much of it is currently applied.
    /// [`SessionClock::record`] returns the lot in one read.
    ///
    /// Reads never block: the status is
    /// [`clock::ClockProbeStatus::Pending`] until the first probe round
    /// closes, then either a measurement or
    /// [`clock::ClockProbeStatus::Unsupported`] for a peer that never
    /// answered.
    #[must_use]
    pub fn clock(&self) -> &SessionClock {
        &self.clock
    }

    /// Fault-confinement state of the controllers behind this session --
    /// the ISO 11898-1 state machine and its two error counters, as the
    /// peer's `InterfaceState` envelopes report them.
    ///
    /// Read-only and non-blocking, like [`Self::clock`]: the session
    /// worker writes as reports arrive and a control surface reads
    /// whenever it wants to. An interface no peer has reported on is
    /// absent from the map -- which is *not* the same as error-active,
    /// and must not be rendered as if it were.
    #[must_use]
    pub fn controllers(&self) -> &ControllerStates {
        &self.controllers
    }

    /// What the peer said about frames it would not carry — the
    /// per-frame error codes, tallied by code (see
    /// [`crate::rejections`]).
    ///
    /// Read-only and non-blocking, like [`Self::controllers`]. These do
    /// not end the session and are not frames, so they have nowhere
    /// else to go; before this they were logged to `tracing` and
    /// discarded, which is how a rejected transmit could look
    /// identical to one the bus carried.
    #[must_use]
    pub fn rejections(&self) -> &rejections::PerFrameErrors {
        &self.rejections
    }

    /// Bus-error episodes reported on this session (ADR 0060 rule 1):
    /// the sidecar's own account of a fault, as an event with a start,
    /// an end and counts rather than a row per error frame.
    ///
    /// Read-only and non-blocking, like [`Self::controllers`].
    #[must_use]
    pub fn episodes(&self) -> &BusErrorEpisodes {
        &self.episodes
    }

    /// Refused-transmit summaries reported on this session (ADR 0060
    /// rule 4): a peer new enough to batch refusals sends these instead
    /// of one per-frame `Error{TX_REJECTED}`. See [`Self::rejections`]
    /// for the older per-frame path, which stays live alongside this
    /// one for a peer that predates it.
    ///
    /// Read-only and non-blocking, like [`Self::controllers`].
    #[must_use]
    pub fn tx_refusals(&self) -> &rejections::TxRefusals {
        &self.tx_refusals
    }

    /// Dropped-frame spans reported on this session (ADR 0060 rule 3):
    /// the peer's bounded data lane evicted these whole batches rather
    /// than block or silently fall behind. Whoever reads this is
    /// responsible for turning each span into a durable record --
    /// [`FramesDropped::drain`](crate::dropped_frames::FramesDropped::drain)
    /// is the consuming read that keeps a slow poller from seeing the
    /// same span twice.
    ///
    /// Read-only and non-blocking, like [`Self::controllers`].
    #[must_use]
    pub fn dropped_frames(&self) -> &FramesDropped {
        &self.dropped_frames
    }

    /// How many frames the session worker has read off the wire, and how
    /// many of them are still queued for [`CanFrameSource::next_frame`]
    /// (see [`crate::ingest`]) -- what says whether a slow capture is
    /// behind on the wire or behind on this side of it.
    ///
    /// Read-only and non-blocking, like [`Self::controllers`].
    #[must_use]
    pub fn ingest(&self) -> &IngestStats {
        &self.ingest
    }
}

impl CanFrameSource for FrameReceiver {
    type Error = ConnectionError;

    fn next_frame(&mut self) -> Result<Option<CanFrame>, Self::Error> {
        match self.rx.recv() {
            Ok(Ok(frame)) => {
                self.ingest.record_taken();
                Ok(Some(frame))
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Ok(None),
        }
    }
}

/// Transmit half of a remote session. Cloneable so a cyclic scheduler
/// and an interactive panel can both push frames through the same
/// session without coordinating ownership.
///
/// `transmit` enqueues a single-frame `FrameBatch` envelope on the
/// session's outgoing channel. The wire's batching is sender-side
/// only — the server unbatches — so one frame per call is fine.
///
/// Returns `Err(SessionClosed)` once the worker thread has shut down
/// (the user dropped the [`SessionHandle`], the server hung up, or a
/// transport failure tore the session down). A pending in-band server
/// error like `Error::TX_REJECTED` does *not* close the session — the
/// client logs the rejection at `warn` through the `tracing` crate
/// (target `cannet_client`) and keeps the rx loop running. Fatal codes
/// (`UNKNOWN_INTERFACE`, `BUSY`, unrecognised) still surface through
/// [`FrameReceiver::next_frame`]'s `ConnectionError::Server` variant.
#[derive(Clone)]
pub struct SessionTransmitter {
    req_tx: tokio_mpsc::Sender<Envelope>,
}

impl SessionTransmitter {
    /// Send `frame` over the session, addressed to `interface_id`.
    pub fn transmit(&self, interface_id: &str, frame: &CanFrame) -> Result<(), SessionClosed> {
        self.transmit_batch(interface_id, std::slice::from_ref(frame))
    }

    /// Send `frame` **without waiting for room** in the outgoing
    /// channel: a full queue is refused as
    /// [`TransmitRefused::QueueFull`] instead of parking the caller
    /// until the worker drains one.
    ///
    /// This is what a caller on a thread that must stay responsive uses
    /// — a GUI's manual "send this frame now" — because the wait is
    /// unbounded in the only case that matters: the queue is full
    /// exactly when the far end has stopped taking envelopes, and then
    /// the frame the user asked for is late whichever way this returns.
    /// Refusing says so; waiting says nothing and stalls the caller.
    /// [`Self::transmit_batch`] keeps the waiting form for the scheduler
    /// thread, whose whole job is to keep offering frames.
    pub fn try_transmit(
        &self,
        interface_id: &str,
        frame: &CanFrame,
    ) -> Result<(), TransmitRefused> {
        let envelope = Envelope {
            request_id: 0,
            body: Some(Body::FrameBatch(FrameBatch {
                interface_id: interface_id.to_string(),
                recipient_id: String::new(),
                frames: vec![frame_to_proto(frame)],
            })),
        };
        self.req_tx.try_send(envelope).map_err(|e| match e {
            tokio_mpsc::error::TrySendError::Full(_) => TransmitRefused::QueueFull,
            tokio_mpsc::error::TrySendError::Closed(_) => TransmitRefused::Closed,
        })
    }

    /// Reserve room for **one** envelope in the outgoing channel without
    /// waiting, before the caller has prepared what goes in it.
    ///
    /// This is the periodic scheduler's form (ADR 0060 rule 6): it asks
    /// for room first and prepares a period's frames only once it has
    /// some, so a session whose far end has stopped draining costs the
    /// scheduler a refusal rather than a stall -- and a period that finds
    /// no room is never prepared, its counters never stepped. A full
    /// channel is [`TransmitRefused::QueueFull`]; a session that has gone
    /// is [`TransmitRefused::Closed`].
    pub fn try_reserve(&self) -> Result<TransmitPermit<'_>, TransmitRefused> {
        self.req_tx
            .try_reserve()
            .map(TransmitPermit)
            .map_err(|e| match e {
                tokio_mpsc::error::TrySendError::Full(()) => TransmitRefused::QueueFull,
                tokio_mpsc::error::TrySendError::Closed(()) => TransmitRefused::Closed,
            })
    }

    /// Send `frames` over the session as **one** `FrameBatch` envelope,
    /// addressed to `interface_id`, preserving order. The wire protocol
    /// carries batches natively (the server iterates a batch's frames),
    /// so a caller with several frames due at once — the transmit
    /// scheduler's tick — pays channel and proto overhead once instead
    /// of per frame. An empty slice sends nothing.
    pub fn transmit_batch(
        &self,
        interface_id: &str,
        frames: &[CanFrame],
    ) -> Result<(), SessionClosed> {
        if frames.is_empty() {
            return Ok(());
        }
        let envelope = Envelope {
            request_id: 0,
            body: Some(Body::FrameBatch(FrameBatch {
                interface_id: interface_id.to_string(),
                recipient_id: String::new(),
                frames: frames.iter().map(frame_to_proto).collect(),
            })),
        };
        // `blocking_send` waits if the queue is full but errors if the
        // receive side has been dropped — which is exactly what
        // "session closed" means here. Called from a synchronous Tauri
        // command, never from inside the runtime, so blocking is fine.
        self.req_tx
            .blocking_send(envelope)
            .map_err(|_| SessionClosed)
    }

    /// Push a hardware configuration to `interface_id`.
    ///
    /// `speed_bps` is the nominal (arbitration-phase) bitrate.
    /// `fd_enabled` flips the interface into CAN-FD mode; when set,
    /// `fd_data_speed_bps` is the data-phase bitrate (a value of `0`
    /// means "same as nominal"). The sidecar reconfigures the channel
    /// by close+reopen only when the configuration actually changed, so
    /// live `FrameBatch` flow on this interface resumes within a few
    /// hundred milliseconds.
    ///
    /// Conflict semantics across concurrent clients are whatever the
    /// underlying driver does on reopen (ADR 0022). Errors come back
    /// as a wire `LogMessage` (level Error) on this session, not as a
    /// synchronous response from this call — the caller observes
    /// success indirectly via subsequent frame flow.
    pub fn configure_bus(
        &self,
        interface_id: &str,
        speed_bps: u64,
        fd_enabled: bool,
        fd_data_speed_bps: u64,
    ) -> Result<(), SessionClosed> {
        let envelope = Envelope {
            request_id: 0,
            body: Some(Body::ConfigureBus(ConfigureBus {
                interface_id: interface_id.to_string(),
                speed_bps,
                fd_data_speed_bps,
                fd_enabled,
            })),
        };
        self.req_tx
            .blocking_send(envelope)
            .map_err(|_| SessionClosed)
    }

    /// Change how many error frames of each bus-error episode this
    /// session receives on `interface_id` (ADR 0060); `None` is the
    /// server's default (16). Sent as a repeat `Subscribe`, which
    /// changes nothing else about the subscription.
    pub fn set_max_error_frames_per_episode(
        &self,
        interface_id: &str,
        cap: Option<u32>,
    ) -> Result<(), SessionClosed> {
        let envelope = Envelope {
            request_id: 0,
            body: Some(Body::Subscribe(Subscribe {
                interface_id: interface_id.to_string(),
                max_error_frames_per_episode: cap,
            })),
        };
        self.req_tx
            .blocking_send(envelope)
            .map_err(|_| SessionClosed)
    }
}

/// Room for one envelope in a session's outgoing channel, held by the
/// caller of [`SessionTransmitter::try_reserve`]. Sending through it
/// cannot wait and cannot fail for want of room; dropping it unused
/// gives the room back.
pub struct TransmitPermit<'a>(tokio_mpsc::Permit<'a, Envelope>);

impl TransmitPermit<'_> {
    /// Send `frames` as one `FrameBatch` envelope addressed to
    /// `interface_id`, in order, into the reserved room. An empty slice
    /// sends nothing and gives the room back.
    pub fn send_batch(self, interface_id: &str, frames: &[CanFrame]) {
        if frames.is_empty() {
            return;
        }
        self.0.send(Envelope {
            request_id: 0,
            body: Some(Body::FrameBatch(FrameBatch {
                interface_id: interface_id.to_string(),
                recipient_id: String::new(),
                frames: frames.iter().map(frame_to_proto).collect(),
            })),
        });
    }
}

/// Why [`SessionTransmitter::try_transmit`] (or
/// [`SessionTransmitter::try_reserve`]) did not enqueue a frame.
/// The two cases read differently to a user: one says the session is
/// gone, the other says it is alive but not draining.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransmitRefused {
    /// The session is no longer alive — see [`SessionClosed`].
    Closed,
    /// The outgoing channel is full: the session is up, but the far end
    /// is not taking envelopes fast enough to make room for this one.
    QueueFull,
}

impl std::fmt::Display for TransmitRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => SessionClosed.fmt(f),
            Self::QueueFull => f.write_str(
                "the remote session's outgoing queue is full: the server is not \
                 keeping up, and the frame was not sent",
            ),
        }
    }
}

impl std::error::Error for TransmitRefused {}

/// Returned by [`SessionTransmitter::transmit`] when the session is
/// no longer alive — typically because the user disconnected, the
/// server hung up, or a transport-level failure tore the session down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionClosed;

impl std::fmt::Display for SessionClosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("remote session is closed")
    }
}

impl std::error::Error for SessionClosed {}

/// Shutdown handle for a remote session. Drop it (or call
/// [`Self::shutdown`]) to disconnect; the worker thread exits and any
/// [`FrameReceiver`] sharing the same session sees `Ok(None)` from its
/// next [`CanFrameSource::next_frame`] call.
pub struct SessionHandle {
    shutdown_tx: Option<oneshot::Sender<()>>,
    /// Wakes when the worker thread's closure drops its sending half —
    /// i.e. once the worker has returned and its runtime, with the gRPC
    /// stream inside it, is gone. See [`Self::shutdown_timeout`].
    done_rx: mpsc::Receiver<()>,
    _thread: thread::JoinHandle<()>,
}

impl SessionHandle {
    /// Synchronously signal the worker to disconnect. Equivalent to
    /// dropping the handle; provided for explicitness at call sites.
    pub fn shutdown(self) {
        // Drop fires here, sending the signal.
    }

    /// Signal the worker to disconnect and wait up to `timeout` for it
    /// to finish tearing the session down. Returns whether it finished
    /// inside the budget.
    ///
    /// Signalling alone — [`Self::shutdown`] or a plain drop — is
    /// asynchronous: the worker learns of it on its next poll. A caller
    /// that is about to end the process needs more than that, because a
    /// session torn down by process death is indistinguishable, from the
    /// server's side, from a client that crashed. This is that wait, and
    /// the budget is what stops it turning into a hang when the worker
    /// is wedged.
    #[must_use]
    pub fn shutdown_timeout(mut self, timeout: Duration) -> bool {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        // `Disconnected` is the success case: the worker dropped its
        // sender on the way out.
        !matches!(
            self.done_rx.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Timeout)
        )
    }
}

impl Drop for SessionHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            // Best-effort: the receiver may already have woken on its
            // own (e.g. the server closed the stream).
            let _ = tx.send(());
        }
    }
}

/// Classify a server-side [`cannet_wire::proto::Error::Code`] as
/// per-frame (non-fatal) or session-fatal.
///
/// Per-frame codes — `NOT_SUBSCRIBED`, `TX_REJECTED`, `NO_ACKNOWLEDGER`
/// — refer to a single transmit; the session keeps running and the
/// receiver keeps yielding frames. Fatal codes — `UNKNOWN_INTERFACE`
/// (subscribe target nonexistent) and `BUSY` (single-client server) —
/// end the rx loop and surface through [`FrameReceiver::next_frame`].
/// `UNSPECIFIED` and unrecognised codes are treated as fatal so a
/// new code variant can't accidentally be silently swallowed.
fn is_per_frame_error_code(code: i32) -> bool {
    use cannet_wire::proto::error::Code;
    matches!(
        Code::try_from(code),
        Ok(Code::NotSubscribed | Code::TxRejected | Code::NoAcknowledger),
    )
}

fn run_worker(
    config: &ConnectConfig,
    subscriptions: Vec<Subscription>,
    frame_tx: mpsc::Sender<Result<CanFrame, ConnectionError>>,
    ingest: &IngestStats,
    ready_tx: mpsc::SyncSender<Result<SessionReady, ConnectionError>>,
    shutdown_rx: oneshot::Receiver<()>,
) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            let _ = ready_tx.send(Err(ConnectionError::Runtime(e.to_string())));
            return;
        }
    };
    runtime.block_on(async move {
        run_session(
            config,
            subscriptions,
            frame_tx,
            ingest,
            ready_tx,
            shutdown_rx,
        )
        .await;
    });
}

#[allow(clippy::too_many_lines)]
async fn run_session(
    config: &ConnectConfig,
    subscriptions: Vec<Subscription>,
    frame_tx: mpsc::Sender<Result<CanFrame, ConnectionError>>,
    ingest: &IngestStats,
    ready_tx: mpsc::SyncSender<Result<SessionReady, ConnectionError>>,
    mut shutdown_rx: oneshot::Receiver<()>,
) {
    let mut client = match config.client().await {
        Ok(c) => c,
        Err(e) => {
            let _ = ready_tx.send(Err(e));
            return;
        }
    };

    let (req_tx, req_rx) = tokio_mpsc::channel::<Envelope>(REQUEST_CHANNEL_DEPTH);
    for (index, sub) in subscriptions.iter().enumerate() {
        if let Some(cfg) = sub.config {
            let envelope = Envelope {
                request_id: 0,
                body: Some(Body::ConfigureBus(ConfigureBus {
                    interface_id: sub.interface_id.clone(),
                    speed_bps: cfg.speed_bps,
                    fd_data_speed_bps: cfg.fd_data_speed_bps,
                    fd_enabled: cfg.fd_enabled,
                })),
            };
            if req_tx.send(envelope).await.is_err() {
                let _ = ready_tx.send(Err(ConnectionError::Session(
                    "request channel closed before configure was sent".into(),
                )));
                return;
            }
        }
        let envelope = subscribe_envelope(sub, subscribe_request_id(index));
        if req_tx.send(envelope).await.is_err() {
            let _ = ready_tx.send(Err(ConnectionError::Session(
                "request channel closed before subscribes were sent".into(),
            )));
            return;
        }
    }

    let response = match client.session(ReceiverStream::new(req_rx)).await {
        Ok(r) => r,
        Err(s) => {
            let _ = ready_tx.send(Err(ConnectionError::from(s)));
            return;
        }
    };

    // Resolved-subscription state. For non-factory subscribes the
    // allocation is fixed up-front; for factory subscribes we wait
    // for `InterfaceAllocated` envelopes before signalling readiness
    // and populate the allocated id then.
    let mut resolved: Vec<ResolvedSubscription> = subscriptions
        .iter()
        .map(|s| ResolvedSubscription {
            requested_id: s.interface_id.clone(),
            channel: s.channel,
            allocated_id: None,
        })
        .collect();
    // Indices into `resolved` for the not-yet-matched factory
    // subscribes. An `InterfaceAllocated` is matched by the request id
    // it echoes; a server that echoes none answers in send order
    // (`take_allocation`).
    let mut pending_allocations: std::collections::VecDeque<usize> = subscriptions
        .iter()
        .enumerate()
        .filter_map(|(i, s)| if s.allocates { Some(i) } else { None })
        .collect();

    // `id_to_channel` is what the rx-pump arm below uses to tag
    // incoming frames. Seed it with the non-factory ids; factory
    // entries are added once `InterfaceAllocated` arrives. Keyed by
    // the id a batch is addressed to (`channel_for_batch`).
    let mut id_to_channel = std::collections::HashMap::with_capacity(subscriptions.len());
    for sub in &subscriptions {
        if !sub.allocates {
            id_to_channel.insert(sub.interface_id.clone(), sub.channel);
        }
    }
    // Keep the request side of the bidi stream alive for the session's
    // lifetime — dropping it would close the request half early.
    let req_tx_for_handle = req_tx.clone();
    let _req_tx = req_tx;

    // The clock probe runs alongside everything else rather than
    // gating readiness: a session must come up at the speed of its
    // subscribes, and a server that never answers must cost nothing
    // but a status of `Unsupported` once the window closes.
    let clock = SessionClock::pending();
    // Filled in by the `InterfaceState` arm below and read through the
    // session handle; the clone handed to the caller shares this map.
    let controllers = ControllerStates::new();
    // Same shape, same reason: written by the `Error` arm below, read
    // through the session handle by whatever reports it.
    let rejections = rejections::PerFrameErrors::new();
    // Same shape again (ADR 0060): written by the `BusErrorEpisode`,
    // `TxRefusals` and `FramesDropped` arms below.
    let episodes = BusErrorEpisodes::new();
    let tx_refusals = rejections::TxRefusals::new();
    let dropped_frames = FramesDropped::new();
    let mut slew = OffsetSlew::default();
    let mut clock_samples: Vec<ClockSample> = Vec::with_capacity(CLOCK_PROBE_COUNT);
    let mut probes_sent = 0usize;
    let mut rounds = clock::ProbeRounds::new();
    // How many consecutive rounds in a row have been discarded for an
    // untrustworthy δ (ADR 0060 rule 8): logged once per run, at
    // `warn`, rather than once per round.
    let mut discarded_delay_rounds: u32 = 0;
    let mut probe_spacing = tokio::time::interval(CLOCK_PROBE_SPACING);
    // Ticks accumulated while the branch is disabled between rounds
    // must not fire the next round's burst all at once with no spacing
    // to distinguish its exchanges.
    probe_spacing.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // One timer, two meanings: the current round's reply deadline while
    // `probing`, and the wait until the next round otherwise. Keeping
    // it single means every round is opened and closed in exactly one
    // place.
    let probe_timer = tokio::time::sleep(CLOCK_PROBE_DEADLINE);
    tokio::pin!(probe_timer);

    let mut stream = response.into_inner();
    let mut ready_sent = false;
    let mut maybe_ready = Some(ready_tx);
    // Signal readiness now if there's nothing to wait for.
    if pending_allocations.is_empty() {
        if let Some(tx) = maybe_ready.take() {
            let _ = tx.send(Ok(SessionReady {
                req_tx: req_tx_for_handle.clone(),
                resolved: resolved.clone(),
                clock: clock.clone(),
                controllers: controllers.clone(),
                rejections: rejections.clone(),
                episodes: episodes.clone(),
                tx_refusals: tx_refusals.clone(),
                dropped_frames: dropped_frames.clone(),
            }));
        }
        ready_sent = true;
    }
    loop {
        tokio::select! {
            biased;
            // Treat a shutdown signal as the highest-priority branch so a
            // pending FrameBatch in the stream can't keep the worker
            // alive after the user has dropped the source.
            _ = &mut shutdown_rx => return,
            // Send the start-up probe burst. `try_send` rather than an
            // await: the probe is best-effort and must never be the
            // thing holding this loop up. A full queue just means the
            // next tick tries again, inside the deadline below.
            _ = probe_spacing.tick(), if rounds.in_round() && probes_sent < CLOCK_PROBE_COUNT => {
                let t1 = wall_clock_ns();
                if req_tx_for_handle
                    .try_send(Envelope {
                        request_id: 0,
                        body: Some(Body::ClockProbe(ClockProbe { t1 })),
                    })
                    .is_ok()
                {
                    rounds.record_probe_sent(t1);
                    probes_sent += 1;
                }
            }
            // Either the round's window closed — on its deadline, or
            // early because every probe came back — or the wait between
            // rounds is over and it is time to ask again.
            () = &mut probe_timer, if rounds.armed() => {
                if rounds.in_round() {
                    // Whatever arrived is what the measurement rests
                    // on. `Measured` is the only outcome that retargets
                    // the slew; `NoReplies` and `DelayExceeded` both
                    // leave the last offset standing (ADR 0060 rule 8).
                    // A run of delay-discarded rounds logs once, not
                    // once per round.
                    match clock.settle_round(&clock_samples, wall_clock_ns()) {
                        RoundOutcome::Measured(measured) => {
                            slew.retarget(measured.offset_ns);
                            clock.publish_applied(slew.applied_ns());
                            discarded_delay_rounds = 0;
                        }
                        RoundOutcome::NoReplies => {
                            discarded_delay_rounds = 0;
                        }
                        RoundOutcome::DelayExceeded { delay_ns } => {
                            discarded_delay_rounds += 1;
                            if discarded_delay_rounds == 1 {
                                tracing::warn!(
                                    target: "cannet_client",
                                    delay_ns,
                                    "clock probe round discarded: round-trip delay \
                                     exceeded the step threshold, last offset kept",
                                );
                            } else {
                                tracing::debug!(
                                    target: "cannet_client",
                                    delay_ns,
                                    discarded_delay_rounds,
                                    "clock probe round discarded again (delay)",
                                );
                            }
                        }
                    }
                } else {
                    clock_samples.clear();
                    probes_sent = 0;
                }
                let now = tokio::time::Instant::now();
                match rounds.advance(clock.ever_measured()) {
                    clock::ProbeStep::AwaitReplies => {
                        probe_timer.as_mut().reset(now + CLOCK_PROBE_DEADLINE);
                    }
                    clock::ProbeStep::WaitForNextRound => {
                        probe_timer.as_mut().reset(now + CLOCK_REPROBE_INTERVAL);
                    }
                    clock::ProbeStep::Stop => {}
                }
            }
            message = stream.next() => match message {
                Some(Ok(envelope)) => match envelope.body {
                    Some(Body::FrameBatch(batch)) => {
                        let Some(channel) = channel_for_batch(&id_to_channel, &batch)
                        else {
                            continue;
                        };
                        for proto_frame in batch.frames {
                            match proto_to_frame(&proto_frame, channel) {
                                Ok(mut frame) => {
                                    // The one place the peer's clock is
                                    // corrected for. Everything
                                    // downstream — the pump, the store,
                                    // every view — sees a frame like
                                    // any other from any other source,
                                    // which is what keeps a
                                    // pre-corrected source just a
                                    // source (ADR 0046).
                                    frame.timestamp_ns =
                                        slew.correct(frame.timestamp_ns);
                                    clock.publish_applied(slew.applied_ns());
                                    if frame_tx.send(Ok(frame)).is_err() {
                                        return;
                                    }
                                    ingest.record_read();
                                }
                                Err(e) => {
                                    let _ = frame_tx.send(Err(ConnectionError::Decode(e)));
                                    return;
                                }
                            }
                        }
                    }
                    Some(Body::InterfaceAllocated(alloc)) => {
                        if let Some(idx) =
                            take_allocation(&mut pending_allocations, envelope.request_id)
                        {
                            resolved[idx].allocated_id = Some(alloc.interface_id.clone());
                            id_to_channel.insert(
                                alloc.interface_id,
                                resolved[idx].channel,
                            );
                            if pending_allocations.is_empty() && !ready_sent {
                                if let Some(tx) = maybe_ready.take() {
                                    let _ = tx.send(Ok(SessionReady {
                                        req_tx: req_tx_for_handle.clone(),
                                        resolved: resolved.clone(),
                                        clock: clock.clone(),
                                        controllers: controllers.clone(),
                                        rejections: rejections.clone(),
                                        episodes: episodes.clone(),
                                        tx_refusals: tx_refusals.clone(),
                                        dropped_frames: dropped_frames.clone(),
                                    }));
                                }
                                ready_sent = true;
                            }
                        }
                    }
                    Some(Body::Error(err)) => {
                        // A server-side error during the
                        // wait-for-allocation phase is reported back
                        // through the readiness channel so the caller
                        // sees `connect_and_subscribe` fail, not a
                        // post-success rx error.
                        if !ready_sent {
                            if let Some(tx) = maybe_ready.take() {
                                let _ = tx.send(Err(ConnectionError::Server {
                                    code: err.code,
                                    message: err.message,
                                    interface_id: err.interface_id,
                                }));
                            }
                            return;
                        }
                        // Per-frame errors (a transmit was rejected, a
                        // FrameBatch hit a non-subscribed interface,
                        // a virtual-bus transmit reached no listener)
                        // should not tear the session down. Surface
                        // them through `tracing` so they're visible to
                        // an attached subscriber, and continue the rx
                        // loop. Genuinely fatal codes still bubble out.
                        if is_per_frame_error_code(err.code) {
                            tracing::warn!(
                                target: "cannet_client",
                                code = err.code,
                                "server reported per-frame error: {}",
                                err.message,
                            );
                            // …and, unlike the log line, somewhere a
                            // reader can reach. A peer refusing
                            // transmits at bus rate produces thousands
                            // of these a second, so this is a tally,
                            // not a stream.
                            rejections.record(err.code, &err.message);
                            continue;
                        }
                        let _ = frame_tx.send(Err(ConnectionError::Server {
                            code: err.code,
                            message: err.message,
                            interface_id: err.interface_id,
                        }));
                        return;
                    }
                    Some(Body::ClockReply(reply)) => {
                        // t4 first: anything done before sampling it
                        // lands in the measured delay.
                        let t4 = wall_clock_ns();
                        // Round correlation (ADR 0060 rule 8): a reply
                        // whose t1 precedes this round's first probe
                        // belongs to an earlier, already-closed round
                        // and must not join this one's sample set.
                        if rounds.reply_in_round(reply.t1) {
                            clock_samples.push(clock::sample(
                                reply.t1, reply.t2, reply.t3, t4,
                            ));
                            if clock_samples.len() >= CLOCK_PROBE_COUNT {
                                // A complete round has no reason to
                                // wait out its deadline. Firing the
                                // timer rather than settling here keeps
                                // one place that closes a round.
                                probe_timer
                                    .as_mut()
                                    .reset(tokio::time::Instant::now());
                            }
                        }
                    }
                    Some(Body::InterfaceState(state)) => {
                        // The controller's own account of why a bus is
                        // unwell. It is not a frame, so it does not go
                        // out on the frame channel; it lands in the
                        // session's controller map, which
                        // `FrameReceiver::controllers` reads.
                        controllers.record(
                            &state.interface_id,
                            state.state,
                            state.tec,
                            state.rec,
                            state.rx_overruns,
                            state.as_of_ns,
                        );
                    }
                    // Bus-fault reports (ADR 0060): the sidecar's
                    // episode, refusal-summary and dropped-frames
                    // control-lane messages, folded into the
                    // per-interface state `FrameReceiver::episodes`,
                    // `::tx_refusals` and `::dropped_frames` read.
                    Some(Body::BusErrorEpisode(episode)) => {
                        let kind = episode.count_by_kind.unwrap_or_default();
                        episodes.record(
                            &episode.interface_id,
                            episodes::BusErrorEpisode {
                                seq: episode.seq,
                                first_ns: episode.first_ns,
                                last_ns: episode.last_ns,
                                count: episode.count,
                                count_by_kind: episodes::ErrorKindCounts {
                                    ack: kind.ack,
                                    bit: kind.bit,
                                    form: kind.form,
                                    stuff: kind.stuff,
                                    crc: kind.crc,
                                    other: kind.other,
                                    unknown: kind.unknown,
                                },
                                tx_count: episode.tx_count,
                                rx_count: episode.rx_count,
                                tec: episode.tec,
                                rec: episode.rec,
                                open: episode.open,
                            },
                        );
                    }
                    Some(Body::TxRefusals(refusal)) => {
                        tx_refusals.record(
                            &refusal.interface_id,
                            refusal.reason,
                            refusal.count,
                            refusal.first_ns,
                            refusal.last_ns,
                            &refusal.last_message,
                            refusal.flush_count,
                            refusal.last_flush_ns,
                        );
                    }
                    Some(Body::FramesDropped(dropped)) => {
                        dropped_frames.record(
                            &dropped.interface_id,
                            dropped.count,
                            dropped.first_ns,
                            dropped.last_ns,
                        );
                    }
                    // Subscribe / Unsubscribe round-trips (a peer
                    // echoing the request) are ignored; wire `Log`
                    // envelopes (ADR 0014) and the remaining
                    // virtual-bus / hardware-server envelopes
                    // (`ConfigureBus`, `AttachBridge`, `DetachBridge`)
                    // have no consumer in this crate; the GUI host
                    // bridges them into its own surfaces. A `ClockProbe`
                    // is a client→server envelope, so one arriving here
                    // is a peer echoing. `None` is the no-body case.
                    // All drop.
                    Some(
                        Body::Log(_)
                        | Body::Subscribe(_)
                        | Body::Unsubscribe(_)
                        | Body::ConfigureBus(_)
                        | Body::AttachBridge(_)
                        | Body::DetachBridge(_)
                        | Body::ClockProbe(_),
                    )
                    | None => {}
                },
                Some(Err(status)) => {
                    if !ready_sent {
                        if let Some(tx) = maybe_ready.take() {
                            let _ = tx.send(Err(ConnectionError::from(status)));
                        }
                        return;
                    }
                    let _ = frame_tx.send(Err(ConnectionError::from(status)));
                    return;
                }
                None => {
                    if !ready_sent {
                        if let Some(tx) = maybe_ready.take() {
                            let _ = tx.send(Err(ConnectionError::Session(
                                "server closed stream before allocating".into(),
                            )));
                        }
                    }
                    return;
                }
            },
        }
    }
}

/// Errors surfaced by [`list_interfaces`] and
/// [`RemoteCanFrameSource::next_frame`].
#[derive(Debug)]
pub enum ConnectionError {
    /// The gRPC transport failed to connect to the server.
    Connect(String),
    /// The server presented a certificate whose fingerprint is not the
    /// pinned one — or none was pinned yet. The handshake was refused
    /// before any request was made, so nothing was disclosed to the
    /// peer. Both fingerprints are in the `SHA256:` display form the
    /// server prints, so a prompt can show them verbatim; `expected` is
    /// `None` on a first contact.
    ///
    /// Terminal: retrying reaches the same server with the same
    /// certificate. A new identity has to be accepted by the user.
    PinMismatch {
        expected: Option<String>,
        observed: String,
    },
    /// The server refused the credential presented (or its absence).
    ///
    /// Terminal for the same reason: the token will not become correct
    /// by asking again.
    Unauthenticated,
    /// The server does not serve the protocol package this client
    /// speaks. `served` is what it answered `ServerInfo` with — empty
    /// only from a server that claims to serve nothing.
    ///
    /// Terminal (ADR 0059): a breaking protocol change is a new
    /// package, and no amount of retrying adds one to a running server.
    /// The client migrates, or the server serves the old major beside
    /// the new one for its deprecation window.
    IncompatibleProtocol { served: Vec<String> },
    /// The server does not implement an RPC this client called — an
    /// `UNIMPLEMENTED` status.
    ///
    /// Terminal for the same reason, and it covers the pre-`ServerInfo`
    /// case: a peer that cannot even be asked which packages it serves
    /// is not one this client can talk to, and retrying it forever
    /// makes an incompatible server look like a flapping one.
    Unimplemented(String),
    /// The address names a scheme that contradicts how the connection
    /// is protected — a pinned server dialled over `http://`. Raised
    /// before any packet is sent.
    InsecureScheme { address: String },
    /// The bearer token configured for this server cannot be sent as
    /// gRPC metadata, which is ASCII-only.
    InvalidToken,
    /// The Session RPC could not be opened.
    Session(String),
    /// The server reported a tonic-level status error (transport-layer
    /// failure, mid-stream error, etc.).
    Status(String),
    /// The server reported an in-band [`cannet_wire::proto::Error`]
    /// envelope, naming the interface it concerns when it concerns one.
    Server {
        code: i32,
        message: String,
        interface_id: Option<String>,
    },
    /// A wire frame failed to decode into a `CanFrame`.
    Decode(ProtoConversionError),
    /// Constructing the worker tokio runtime failed.
    Runtime(String),
    /// Spawning the worker thread failed.
    Thread(String),
}

impl std::fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connect(m) => write!(f, "failed to connect: {m}"),
            Self::PinMismatch {
                expected: Some(expected),
                observed,
            } => write!(
                f,
                "the server's certificate has changed: expected {expected}, got {observed}"
            ),
            Self::PinMismatch {
                expected: None,
                observed,
            } => write!(
                f,
                "the server's certificate {observed} has not been accepted yet"
            ),
            Self::Unauthenticated => write!(f, "the server rejected the access token"),
            Self::IncompatibleProtocol { served } if served.is_empty() => write!(
                f,
                "serves no protocol packages; this client speaks {PROTOCOL_PACKAGE}"
            ),
            Self::IncompatibleProtocol { served } => write!(
                f,
                "serves {}; this client speaks {PROTOCOL_PACKAGE}",
                served.join(", ")
            ),
            Self::Unimplemented(detail) if detail.is_empty() => write!(
                f,
                "the server does not implement an RPC this client calls; this client speaks {PROTOCOL_PACKAGE}"
            ),
            Self::Unimplemented(detail) => write!(
                f,
                "the server does not implement an RPC this client calls ({detail}); this client speaks {PROTOCOL_PACKAGE}"
            ),
            Self::InsecureScheme { address } => write!(
                f,
                "{address} names an unencrypted scheme, but this server is reached over TLS"
            ),
            Self::InvalidToken => {
                write!(
                    f,
                    "the access token contains characters that cannot be sent"
                )
            }
            Self::Session(m) => write!(f, "failed to open session: {m}"),
            Self::Status(m) => write!(f, "rpc status error: {m}"),
            Self::Server {
                code,
                message,
                interface_id: Some(id),
            } => write!(f, "server error on {id} (code {code}): {message}"),
            Self::Server {
                code,
                message,
                interface_id: None,
            } => write!(f, "server error (code {code}): {message}"),
            Self::Decode(e) => write!(f, "wire frame decode error: {e}"),
            Self::Runtime(m) => write!(f, "tokio runtime construction failed: {m}"),
            Self::Thread(m) => write!(f, "client worker thread error: {m}"),
        }
    }
}

impl std::error::Error for ConnectionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Decode(e) => Some(e),
            _ => None,
        }
    }
}

impl From<tonic::Status> for ConnectionError {
    /// Two statuses get their own variant because they are the ones a
    /// caller must not retry. `unauthenticated`: the server's gate
    /// refused the credential (ADR 0041), and asking again with the
    /// same one is hammering, not recovery. `unimplemented`: the server
    /// does not have the RPC at all (ADR 0059), which is what an
    /// incompatible protocol looks like on any call — retrying made one
    /// indistinguishable from a server that keeps flapping. Everything
    /// else stays an opaque status.
    fn from(status: tonic::Status) -> Self {
        match status.code() {
            tonic::Code::Unauthenticated => Self::Unauthenticated,
            tonic::Code::Unimplemented => Self::Unimplemented(status.message().into()),
            _ => Self::Status(status.message().into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(interface_id: &str, recipient_id: &str) -> FrameBatch {
        FrameBatch {
            interface_id: interface_id.into(),
            recipient_id: recipient_id.into(),
            frames: vec![],
        }
    }

    #[test]
    fn the_listed_role_decides_whether_a_subscribe_allocates() {
        let listed = |id: &str, role: cannet_wire::proto::InterfaceRole| {
            Interface::from(cannet_wire::proto::Interface {
                id: id.into(),
                role: role.into(),
                ..cannet_wire::proto::Interface::default()
            })
        };
        // Named nothing like `virtual:` on purpose: the role decides.
        let factory = listed("shared", cannet_wire::proto::InterfaceRole::Factory);
        let channel = listed("virtual:bus0", cannet_wire::proto::InterfaceRole::Channel);
        assert!(factory.is_factory);
        assert!(!channel.is_factory);
        assert!(Subscription::for_interface(&factory, 2).allocates);
        assert!(!Subscription::for_interface(&channel, 2).allocates);
        assert_eq!(Subscription::for_interface(&factory, 2).channel, 2);
    }

    #[test]
    fn a_batch_is_routed_by_its_recipient_whatever_the_ids_look_like() {
        // Ids are opaque: a factory's participants need share nothing
        // with its id. "alpha" is our allocated participant; "zeta" is
        // the sender, an id this session never subscribed to.
        let routes = std::collections::HashMap::from([
            ("alpha".to_string(), 3_u8),
            ("pcan:1".to_string(), 0_u8),
        ]);
        assert_eq!(channel_for_batch(&routes, &batch("zeta", "alpha")), Some(3));
        assert_eq!(channel_for_batch(&routes, &batch("pcan:1", "")), Some(0));
        assert_eq!(channel_for_batch(&routes, &batch("zeta", "")), None);
        assert_eq!(channel_for_batch(&routes, &batch("pcan:1", "omega")), None);
    }
    use cannet_wire::proto::error::Code;

    #[test]
    fn a_configs_debug_output_never_carries_the_token() {
        // `ConnectConfig` is public, so a downstream consumer's
        // `tracing::debug!(?config)` is one line away at all times. The
        // token has to be unprintable at the type, the way the server
        // keeps `Debug` off `AccessToken` entirely — a convention that
        // every call site has to remember is not a guarantee.
        let config = ConnectConfig::pinned_with_token(
            "bench:50051",
            CertPin::parse("SHA256:cs3ZAB6bqcYQMSlAn4EPl1BC/YPtVN4V1PDT5DL5aOU").unwrap(),
            "the-bearer-token-value",
        );
        let rendered = format!("{config:?}");
        assert!(
            !rendered.contains("the-bearer-token-value"),
            "the token must not be printable: {rendered}"
        );
        // The shape is still debuggable: address, pin, and the fact
        // that a credential is held.
        assert!(rendered.contains("bench:50051"), "{rendered}");
        assert!(rendered.contains("redacted"), "{rendered}");
    }

    #[test]
    fn transmit_batch_sends_one_envelope_with_all_frames_in_order() {
        // A scheduler tick's due frames for one interface ride one
        // Envelope — not one per frame — so per-envelope channel and
        // proto overhead stops scaling with message count.
        let (tx, mut rx) = tokio_mpsc::channel::<Envelope>(4);
        let t = SessionTransmitter { req_tx: tx };
        let frames: Vec<CanFrame> = (0..3u32)
            .map(|i| {
                CanFrame::classic(
                    u64::from(i),
                    0,
                    cannet_core::CanId::standard(0x100 + i).unwrap(),
                    cannet_core::Direction::Tx,
                    vec![u8::try_from(i).unwrap()],
                )
                .unwrap()
            })
            .collect();
        t.transmit_batch("if0", &frames).unwrap();
        let env = rx.try_recv().expect("one envelope");
        let Some(Body::FrameBatch(batch)) = env.body else {
            panic!("expected FrameBatch");
        };
        assert_eq!(batch.interface_id, "if0");
        assert_eq!(batch.frames.len(), 3);
        assert_eq!(
            batch.frames.iter().map(|f| f.can_id).collect::<Vec<_>>(),
            vec![0x100, 0x101, 0x102],
        );
        assert!(rx.try_recv().is_err(), "exactly one envelope");
    }

    #[test]
    fn a_full_queue_refuses_a_manual_send_instead_of_waiting_for_room() {
        // The manual-send path answers a command a view is waiting on,
        // so it may not park on a queue the far end has stopped
        // draining: it reports the refusal and lets the caller show it
        // (ADR 0048). `transmit_batch` keeps the waiting form for the
        // scheduler thread — pinned below, so the difference between
        // the two is not left to the reader.
        let (tx, mut rx) = tokio_mpsc::channel::<Envelope>(1);
        let t = SessionTransmitter { req_tx: tx };
        let frame = CanFrame::classic(
            0,
            0,
            cannet_core::CanId::standard(0x100).unwrap(),
            cannet_core::Direction::Tx,
            vec![1],
        )
        .unwrap();

        t.try_transmit("if0", &frame).expect("room for the first");
        assert_eq!(
            t.try_transmit("if0", &frame),
            Err(TransmitRefused::QueueFull),
            "the queue is full and the caller is told so",
        );
        assert!(
            TransmitRefused::QueueFull.to_string().contains("not"),
            "the message says the server is not keeping up: {}",
            TransmitRefused::QueueFull,
        );

        // The waiting form, on the same full queue: still blocked after
        // a delay the non-blocking one answered within microseconds.
        let waiter = SessionTransmitter {
            req_tx: t.req_tx.clone(),
        };
        let blocked = std::thread::spawn(move || waiter.transmit("if0", &frame));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(
            !blocked.is_finished(),
            "`transmit` waits for room — that is why the manual path does not use it",
        );
        // Drain, so the parked sender finishes and the thread joins.
        rx.blocking_recv().expect("the first envelope");
        blocked.join().unwrap().expect("sent once there was room");
    }

    #[test]
    fn a_closed_session_refuses_a_manual_send_as_closed_not_as_full() {
        // The two refusals read differently to a user: one says the
        // session is gone, the other says it is up but behind.
        let (tx, rx) = tokio_mpsc::channel::<Envelope>(4);
        let t = SessionTransmitter { req_tx: tx };
        drop(rx);
        let frame = CanFrame::classic(
            0,
            0,
            cannet_core::CanId::standard(0x100).unwrap(),
            cannet_core::Direction::Tx,
            vec![1],
        )
        .unwrap();
        assert_eq!(t.try_transmit("if0", &frame), Err(TransmitRefused::Closed),);
        assert_eq!(
            TransmitRefused::Closed.to_string(),
            SessionClosed.to_string(),
        );
    }

    #[test]
    fn a_reservation_on_a_full_queue_is_refused_at_once_and_one_with_room_sends_a_batch() {
        // The periodic scheduler reserves before it prepares a period
        // (ADR 0060 rule 6): a full channel must answer at once, never
        // park the caller, and the reserved room must carry the batch.
        let (tx, mut rx) = tokio_mpsc::channel::<Envelope>(1);
        let t = SessionTransmitter { req_tx: tx };
        let frame = CanFrame::classic(
            0,
            0,
            cannet_core::CanId::standard(0x100).unwrap(),
            cannet_core::Direction::Tx,
            vec![1],
        )
        .unwrap();
        let permit = t.try_reserve().expect("room for one");
        assert!(
            matches!(t.try_reserve(), Err(TransmitRefused::QueueFull)),
            "the only slot is held",
        );
        permit.send_batch("if0", &[frame.clone(), frame]);
        let env = rx.try_recv().expect("the reserved envelope");
        let Some(Body::FrameBatch(batch)) = env.body else {
            panic!("expected FrameBatch");
        };
        assert_eq!(
            (batch.interface_id.as_str(), batch.frames.len()),
            ("if0", 2)
        );
        // An unused reservation gives the room back.
        drop(t.try_reserve().expect("room again"));
        assert!(t.try_reserve().is_ok());
        drop(rx);
        assert!(matches!(t.try_reserve(), Err(TransmitRefused::Closed)));
    }

    #[test]
    fn transmit_batch_of_nothing_sends_nothing() {
        let (tx, mut rx) = tokio_mpsc::channel::<Envelope>(1);
        let t = SessionTransmitter { req_tx: tx };
        t.transmit_batch("if0", &[]).unwrap();
        assert!(rx.try_recv().is_err(), "no empty batches on the wire");
    }

    #[test]
    fn per_frame_codes_do_not_end_the_session() {
        assert!(is_per_frame_error_code(Code::TxRejected as i32));
        assert!(is_per_frame_error_code(Code::NotSubscribed as i32));
        assert!(is_per_frame_error_code(Code::NoAcknowledger as i32));
    }

    #[test]
    fn fatal_codes_end_the_session() {
        assert!(!is_per_frame_error_code(Code::Unspecified as i32));
        assert!(!is_per_frame_error_code(Code::UnknownInterface as i32));
        assert!(!is_per_frame_error_code(Code::Busy as i32));
    }

    #[test]
    fn unrecognised_codes_are_treated_as_fatal() {
        // A future code variant the client doesn't know about must
        // bubble out rather than be silently swallowed.
        assert!(!is_per_frame_error_code(999));
    }

    #[test]
    fn a_subscribe_carries_its_request_id_and_error_frame_cap() {
        let sub = Subscription::new("peak:0", 1).with_max_error_frames_per_episode(4);
        let env = subscribe_envelope(&sub, 3);
        assert_eq!(env.request_id, 3);
        let Some(Body::Subscribe(s)) = env.body else {
            panic!("expected Subscribe, got {env:?}");
        };
        assert_eq!(s.interface_id, "peak:0");
        assert_eq!(s.max_error_frames_per_episode, Some(4));
        // Unset stays unset: the server's default applies.
        let env = subscribe_envelope(&Subscription::new("peak:0", 1), 1);
        let Some(Body::Subscribe(s)) = env.body else {
            panic!("expected Subscribe, got {env:?}");
        };
        assert_eq!(s.max_error_frames_per_episode, None);
    }

    #[test]
    fn an_allocation_is_matched_by_request_id_and_else_by_send_order() {
        // Subscriptions 0, 2 and 3 are factory subscribes, numbered
        // request ids 1, 3 and 4.
        let mut pending: std::collections::VecDeque<usize> = [0, 2, 3].into();
        // A server that echoes the id answers out of order.
        assert_eq!(take_allocation(&mut pending, 4), Some(3));
        // One that echoes none is paired with the oldest.
        assert_eq!(take_allocation(&mut pending, 0), Some(0));
        // An id that names no pending subscribe matches nothing.
        assert_eq!(take_allocation(&mut pending, 99), None);
        assert_eq!(take_allocation(&mut pending, 3), Some(2));
        assert!(pending.is_empty());
    }

    #[test]
    fn a_new_error_frame_cap_is_a_repeat_subscribe() {
        let (tx, mut rx) = tokio_mpsc::channel::<Envelope>(1);
        let t = SessionTransmitter { req_tx: tx };
        t.set_max_error_frames_per_episode("peak:0", Some(8))
            .unwrap();
        let env = rx.try_recv().expect("one envelope");
        let Some(Body::Subscribe(s)) = env.body else {
            panic!("expected Subscribe, got {env:?}");
        };
        assert_eq!(
            (s.interface_id.as_str(), s.max_error_frames_per_episode),
            ("peak:0", Some(8))
        );
    }
}
