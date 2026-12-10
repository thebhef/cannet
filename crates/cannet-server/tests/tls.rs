//! TLS termination on a cannet endpoint (ADR 0041).
//!
//! The server presents the identity it generated for itself; a client
//! that has been handed that certificate out of band completes a real
//! handshake and a real RPC through it, and a client that speaks
//! plaintext to the same port gets nowhere. Certificate *pinning* — the
//! client-side half of ADR 0041's trust model — is not here: this test
//! trusts the certificate as a CA, which is the plain tonic way to
//! prove the server side terminates TLS correctly.

use std::net::SocketAddr;
use std::sync::Arc;

use cannet_core::BusConfig;
use cannet_server::{install_crypto_provider, ServerIdentity, VirtualBusServerImpl};
use cannet_wire::proto::{cannet_server_client::CannetServerClient, ListInterfacesRequest};
use rustls::crypto::aws_lc_rs::{default_provider, kx_group};
use rustls::crypto::CryptoProvider;
use rustls::{ClientConfig, ClientConnection, NamedGroup, RootCertStore, SupportedProtocolVersion};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::{Certificate, Channel, ClientTlsConfig, Server};

fn bus_config() -> BusConfig {
    BusConfig {
        speed_bps: 500_000,
        fd_data_speed_bps: None,
        fd_enabled: false,
    }
}

/// A TLS-terminating virtual-bus endpoint on an ephemeral port, plus
/// the identity it presents.
async fn spawn_tls_server() -> (
    SocketAddr,
    ServerIdentity,
    tempfile::TempDir,
    JoinHandle<()>,
) {
    install_crypto_provider();
    let dir = tempfile::tempdir().unwrap();
    let identity = ServerIdentity::load_or_generate(dir.path()).unwrap();
    let tls = identity.tls_config();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let stream = TcpListenerStream::new(listener);
    let service = VirtualBusServerImpl::new(bus_config()).into_service();
    let handle = tokio::spawn(async move {
        let _ = Server::builder()
            .tls_config(tls)
            .unwrap()
            .add_service(service)
            .serve_with_incoming(stream)
            .await;
    });
    (addr, identity, dir, handle)
}

#[tokio::test]
async fn a_client_holding_the_certificate_completes_an_rpc_over_tls() {
    let (addr, identity, _dir, handle) = spawn_tls_server().await;

    // `localhost` is one of the SANs on the generated certificate, so a
    // client can name the server without any name-check exemption.
    let tls = ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(identity.cert_pem()))
        .domain_name("localhost");
    let channel = Channel::from_shared(format!("https://localhost:{}", addr.port()))
        .unwrap()
        .tls_config(tls)
        .unwrap()
        .connect()
        .await
        .expect("the handshake should succeed against the server's own certificate");

    let interfaces = CannetServerClient::new(channel)
        .list_interfaces(ListInterfacesRequest {})
        .await
        .expect("ListInterfaces should cross the TLS channel")
        .into_inner();
    assert_eq!(interfaces.interfaces.len(), 1);

    handle.abort();
}

#[tokio::test]
async fn a_client_without_the_certificate_is_refused() {
    let (addr, _identity, _dir, handle) = spawn_tls_server().await;

    // No CA configured: the self-signed certificate chains to nothing
    // the client's roots know, so the handshake must fail rather than
    // fall back to anything.
    let result = Channel::from_shared(format!("https://localhost:{}", addr.port()))
        .unwrap()
        .tls_config(ClientTlsConfig::new().domain_name("localhost"))
        .unwrap()
        .connect()
        .await;
    assert!(
        result.is_err(),
        "an untrusted self-signed certificate must not be accepted"
    );

    handle.abort();
}

#[tokio::test]
async fn a_plaintext_client_gets_nowhere_against_the_tls_port() {
    let (addr, _identity, _dir, handle) = spawn_tls_server().await;

    let channel = Channel::from_shared(format!("http://{addr}")).unwrap();
    let outcome = match channel.connect().await {
        // Plaintext h2 to a TLS listener: the connect may complete at
        // the TCP level, in which case the first RPC is what fails.
        Ok(channel) => CannetServerClient::new(channel)
            .list_interfaces(ListInterfacesRequest {})
            .await
            .err()
            .map(|status| status.to_string()),
        Err(e) => Some(e.to_string()),
    };
    assert!(
        outcome.is_some(),
        "a plaintext client must not reach a TLS endpoint"
    );

    handle.abort();
}

/// One bare TLS handshake against `addr` from a client built on
/// `provider` and limited to `version`, trusting `identity`'s
/// certificate. Answers the key exchange group it agreed.
///
/// rustls directly, not tonic: the point is a client whose offer
/// differs from anything a cannet client sends.
async fn handshake(
    addr: SocketAddr,
    identity: &ServerIdentity,
    provider: CryptoProvider,
    version: &'static SupportedProtocolVersion,
) -> std::io::Result<NamedGroup> {
    let mut roots = RootCertStore::empty();
    for cert in rustls_pemfile::certs(&mut identity.cert_pem()) {
        roots.add(cert?).unwrap();
    }
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[version])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    tokio::task::spawn_blocking(move || {
        let name = "localhost".try_into().unwrap();
        let mut connection = ClientConnection::new(Arc::new(config), name).unwrap();
        let mut socket = std::net::TcpStream::connect(addr)?;
        while connection.is_handshaking() {
            connection.complete_io(&mut socket)?;
        }
        Ok(connection
            .negotiated_key_exchange_group()
            .expect("a finished handshake has agreed a group")
            .name())
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_tls_1_3_client_offering_the_hybrid_agrees_it() {
    let (addr, identity, _dir, handle) = spawn_tls_server().await;

    let group = handshake(addr, &identity, default_provider(), &rustls::version::TLS13)
        .await
        .expect("the hybrid over TLS 1.3 is what the server serves");
    assert_eq!(group, NamedGroup::X25519MLKEM768);

    handle.abort();
}

#[tokio::test]
async fn a_client_offering_only_classical_key_exchange_is_refused() {
    let (addr, identity, _dir, handle) = spawn_tls_server().await;

    // Everything rustls offers short of a post-quantum group (ADR
    // 0064): a session agreed on any of these could be recorded now
    // and decrypted later.
    let classical = CryptoProvider {
        kx_groups: vec![kx_group::X25519, kx_group::SECP256R1, kx_group::SECP384R1],
        ..default_provider()
    };
    let outcome = handshake(addr, &identity, classical, &rustls::version::TLS13).await;
    assert!(
        outcome.is_err(),
        "a classical-only client must not get a session, got {outcome:?}"
    );

    handle.abort();
}

#[tokio::test]
async fn a_tls_1_2_client_is_refused() {
    let (addr, identity, _dir, handle) = spawn_tls_server().await;

    let outcome = handshake(addr, &identity, default_provider(), &rustls::version::TLS12).await;
    assert!(
        outcome.is_err(),
        "TLS 1.2 has no post-quantum key exchange and must not be served, got {outcome:?}"
    );

    handle.abort();
}
