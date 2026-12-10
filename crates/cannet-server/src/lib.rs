//! gRPC server for the cannet wire protocol.
//!
//! Three server modes ship today:
//!
//! - **Hardware proxy** ([`proxy::ProxyServerImpl`]) — the production
//!   role (ADR 0040). One network endpoint in front of an upstream
//!   that speaks the same protocol (a supervised vendor sidecar),
//!   relaying all three RPCs 1:1 with no envelope interpretation, so
//!   remote clients see the real interfaces under their real
//!   identities.
//! - **BLF replay** ([`server::CannetServerImpl`] over a
//!   [`replay::LoopingBlfReplay`]) loads a BLF file once at startup
//!   and streams it on a loop to the subscribed client. Read-only:
//!   client transmits are rejected with `Error::TX_REJECTED`.
//!   Single-client per server.
//! - **Virtual bus** ([`virtual_bus::VirtualBusServerImpl`] over a
//!   [`cannet_core::SharedBus`]) hosts a multi-client virtual CAN
//!   bus (ADR 0021): one factory interface, fan-out with sender
//!   attribution, `NoAcknowledger` on zero-recipient transmits,
//!   runtime `ConfigureBus`.
//!
//! ## Crate layout
//!
//! - [`auth`] — the bearer token clients present and the check every
//!   RPC passes through (ADR 0041).
//! - [`discovery`] — mDNS/DNS-SD advertisement of the hardware proxy
//!   (ADR 0040).
//! - [`identity`] — the server's TLS certificate/key material and the
//!   fingerprint clients pin (ADR 0041).
//! - [`proxy`] — pass-through tonic service over an upstream endpoint.
//! - [`replay`] — pure-data: load a BLF file into memory, partition it by
//!   channel, expose interfaces and frame slices.
//! - [`server`] — BLF replay tonic service.
//! - [`server_info`] — the unversioned `ServerInfo` RPC every mode
//!   answers, unauthenticated, stating which protocol packages this
//!   server serves (ADR 0059).
//! - [`virtual_bus`] — virtual-bus tonic service.
//! - [`bridge_client`] — server-internal gRPC client the virtual-bus
//!   server uses to install a bridge that fronts a remote interface.
//!
//! The CLI binary (`src/main.rs`) is a thin wrapper that parses
//! arguments and chooses one of the services.

pub mod auth;
pub mod bridge_client;
pub mod discovery;
pub mod identity;
pub mod proxy;
pub mod replay;
pub mod server;
pub mod server_info;
pub mod virtual_bus;

pub use auth::{AccessToken, TokenError};
pub use discovery::Advertisement;
pub use identity::{install_crypto_provider, CertFingerprint, IdentityError, ServerIdentity};
pub use proxy::ProxyServerImpl;
pub use replay::{LoopingBlfReplay, ReplayError};
pub use server::CannetServerImpl;
pub use server_info::ServerInfoImpl;
pub use virtual_bus::{VirtualBusServerImpl, VIRTUAL_BUS_FACTORY_ID};

/// The build's version string: `git describe --tags` as captured by
/// `build.rs` (vergen), e.g. `v0.1.0` on a release tag or
/// `v0.1.0-3-gabc1234` for a build a few commits past one. Falls back
/// to the Cargo crate version when the binary was built outside a git
/// checkout (no `VERGEN_GIT_DESCRIBE` set) — the same fallback
/// `apps/gui/src-tauri` uses.
///
/// Three surfaces read it and must not disagree: `--version`, the mDNS
/// TXT record's `ver` key, and [`server_info::ServerInfoImpl`]'s
/// `version` field.
#[must_use]
pub fn build_version() -> &'static str {
    match option_env!("VERGEN_GIT_DESCRIBE") {
        Some(v) if !v.is_empty() && v != "VERGEN_IDEMPOTENT_OUTPUT" => v,
        _ => env!("CARGO_PKG_VERSION"),
    }
}

use cannet_wire::proto::{envelope::Body, error::Code, ClockReply, Envelope, Error as ErrorMsg};

/// Build an in-band `Error` envelope carrying the given wire [`Code`] and
/// message. Shared by both server modes (BLF replay and the virtual bus):
/// the peer sees it as an `Error` variant on the stream. `interface_id`
/// names the interface the error concerns, if any; `request_id` echoes
/// the envelope it answers (0 when it answers none).
pub(crate) fn error_envelope(
    code: Code,
    message: String,
    interface_id: Option<&str>,
    request_id: u64,
) -> Envelope {
    Envelope {
        request_id,
        body: Some(Body::Error(ErrorMsg {
            code: code.into(),
            message,
            interface_id: interface_id.map(str::to_owned),
        })),
    }
}

/// Wall-clock nanoseconds since the Unix epoch — the one scale every
/// timestamp this server puts on the wire uses.
pub(crate) fn wall_clock_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// Answer a `ClockProbe` whose `t1` was echoed in, received at `t2`.
///
/// `t3` is sampled here, as late as a queue-based server can manage:
/// whatever handling time sits between the two shows up in the
/// client's delay estimate rather than in its offset estimate, which
/// is the whole reason the exchange carries both stamps.
///
/// Both are wall-clock readings, not monotonic ones. The client is
/// measuring the distance between its clock and the one this server
/// stamps frames and log messages with; a monotonic reading would
/// answer about a clock nothing on the wire ever sees.
pub(crate) fn clock_reply_envelope(t1: u64, t2: u64) -> Envelope {
    Envelope {
        request_id: 0,
        body: Some(Body::ClockReply(ClockReply {
            t1,
            t2,
            t3: wall_clock_ns(),
        })),
    }
}

/// Bind a virtual-bus server to an ephemeral local port and serve it.
///
/// Binds `127.0.0.1:0`, sends the resolved [`std::net::SocketAddr`] back
/// through `addr_tx` once known, then serves until the future is dropped.
/// A convenience for in-process consumers (tests, the `cannet-perf-measurement`
/// harness) that need a real gRPC endpoint without the CLI binary or
/// hand-rolled `tonic` / `tokio-stream` wiring.
///
/// # Errors
/// Returns the bind or serve error from the OS / `tonic`.
pub async fn serve_virtual_bus_ephemeral(
    config: cannet_core::BusConfig,
    addr_tx: tokio::sync::oneshot::Sender<std::net::SocketAddr>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let _ = addr_tx.send(addr);
    let stream = tokio_stream::wrappers::TcpListenerStream::new(listener);
    tonic::transport::Server::builder()
        .add_service(VirtualBusServerImpl::new(config).into_service())
        // Every client asks `ServerInfo` before its first real call, so
        // a server that does not answer it is one nothing can connect
        // to — including this in-process convenience (ADR 0059).
        .add_service(ServerInfoImpl::new(build_version(), String::new()).into_service())
        .serve_with_incoming(stream)
        .await?;
    Ok(())
}
