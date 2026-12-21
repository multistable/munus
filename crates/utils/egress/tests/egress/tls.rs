// SPDX-License-Identifier: Apache-2.0
//! A certificate authority made for one test run, and a server over TLS on the loopback address
//! whose certificate it signs.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

/// A certificate authority made for one test run.
pub fn authority() -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// A server over TLS on a port of the loopback address, its certificate for a name signed by an
/// authority of its own, answering every call 200 with `secured`; and how many handshakes it
/// finished.
pub struct Tls {
    /// Where it listens.
    pub at: SocketAddr,
    /// The authority that signed its certificate, as PEM.
    pub authority: Vec<u8>,
    /// How many handshakes it finished.
    pub shaken: Arc<AtomicUsize>,
}

impl Tls {
    /// Starts it, its certificate for `127.0.0.1`.
    pub fn start() -> Self {
        Self::named("127.0.0.1")
    }

    /// Starts it, its certificate for `name`.
    pub fn named(name: &str) -> Self {
        let ca = authority();
        let key = KeyPair::generate().unwrap();
        let params = CertificateParams::new(vec![name.to_owned()]).unwrap();
        let certificate = params.signed_by(&key, &ca).unwrap();
        let chain: Vec<CertificateDer<'static>> = vec![certificate.der().clone()];
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = (ServerConfig::builder_with_provider(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .unwrap();
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let shaken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&shaken);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let Ok(mut connection) = rustls::ServerConnection::new(Arc::clone(&config)) else {
                    return;
                };
                let mut tls = rustls::Stream::new(&mut connection, &mut stream);
                let mut asked = [0_u8; 1024];
                if tls.read(&mut asked).is_ok() {
                    counted.fetch_add(1, Ordering::SeqCst);
                    let answer =
                        "HTTP/1.1 200 OK\r\ncontent-length: 7\r\nconnection: close\r\n\r\nsecured";
                    drop(tls.write_all(answer.as_bytes()));
                    drop(tls.flush());
                }
            }
        });
        Self {
            at,
            authority: ca.pem().into_bytes(),
            shaken,
        }
    }

    /// Its URL in `https`.
    pub fn url(&self) -> String {
        format!(
            "https://127.0.0.1:{}/.well-known/agent-card.json",
            self.at.port()
        )
    }
}
