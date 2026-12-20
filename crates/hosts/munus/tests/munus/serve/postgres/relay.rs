// SPDX-License-Identifier: Apache-2.0
//! A server that speaks TLS in front of the tests' Postgres, which speaks none: it answers a
//! connection's request for TLS, makes the handshake with a certificate for `127.0.0.1` that a CA
//! of the run's own signed, and relays what follows; a connection that asks for no TLS is closed.
//! The CA's bundle, and another CA's that signed nothing, are written for the settings to name.

use std::path::PathBuf;
use std::sync::Arc;

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

/// What a connection that asks for TLS sends first: its length, 8, and the request's code.
const ASKS_TLS: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];

/// A TLS server in front of the tests' Postgres, and the bundles of its CA and of another.
pub struct Relay {
    /// The port it listens on, on `127.0.0.1`.
    pub port: u16,
    /// The bundle of the CA that signed its certificate.
    pub bundle: PathBuf,
    /// The bundle of a CA that signed nothing it presents.
    pub other: PathBuf,
}

impl Relay {
    /// Starts a relay to the Postgres at `upstream`, `host:port`, on a thread of its own, its
    /// bundles written in `folder`.
    pub fn start(upstream: &str, folder: &std::path::Path) -> Self {
        std::fs::create_dir_all(folder).unwrap();
        let (ca, other) = (
            issuer("munus program test CA"),
            issuer("munus program other CA"),
        );
        let (bundle, other_bundle) = (folder.join("ca.pem"), folder.join("other.pem"));
        std::fs::write(&bundle, ca.pem()).unwrap();
        std::fs::write(&other_bundle, other.pem()).unwrap();
        let key = KeyPair::generate().unwrap();
        let named = CertificateParams::new(vec!["127.0.0.1".to_owned()]).unwrap();
        let presented = named.signed_by(&key, &ca).unwrap();
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![presented.der().clone(), ca.der().clone()],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
            )
            .unwrap();
        let listening = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listening.set_nonblocking(true).unwrap();
        let port = listening.local_addr().unwrap().port();
        let (acceptor, upstream) = (TlsAcceptor::from(Arc::new(config)), upstream.to_owned());
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener = TcpListener::from_std(listening).unwrap();
                while let Ok((socket, _)) = listener.accept().await {
                    let (acceptor, upstream) = (acceptor.clone(), upstream.clone());
                    tokio::spawn(async move { drop(relayed(socket, &acceptor, &upstream).await) });
                }
            });
        });
        Self {
            port,
            bundle,
            other: other_bundle,
        }
    }
}

/// Returns a CA of its own, named `name`.
pub(super) fn issuer(name: &str) -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name.push(DnType::CommonName, name);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// Answers `socket`: where it asks for TLS, `S`, the handshake, and then each byte relayed to and
/// from the Postgres at `upstream`.
async fn relayed(
    mut socket: TcpStream,
    acceptor: &TlsAcceptor,
    upstream: &str,
) -> std::io::Result<()> {
    let mut first = [0_u8; 8];
    socket.read_exact(&mut first).await?;
    if first != ASKS_TLS {
        return Ok(());
    }
    socket.write_all(b"S").await?;
    let mut secured = acceptor.accept(socket).await?;
    let mut database = TcpStream::connect(upstream).await?;
    tokio::io::copy_bidirectional(&mut secured, &mut database)
        .await
        .map(drop)
}
