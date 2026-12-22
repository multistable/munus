// SPDX-License-Identifier: Apache-2.0
//! `https`: whom a server is trusted by, and the handshake on the connection made to it. The
//! server's certificate chain is verified against the platform's roots, or against a bundle a
//! program gives ([`Client::trusting`](crate::Client::trusting)), and its name against the URL's
//! host, by rustls through aws-lc-rs, the provider the workspace already builds, with TLS 1.2
//! beside 1.3. No client certificate is offered.
//!
//! The platform's trust is made once for a client, at its first call over `https`, so that a
//! client that never calls one never reads the platform's roots.

use std::fmt;
use std::io;
use std::sync::{Arc, OnceLock};

use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ConfigBuilder, RootCertStore, WantsVerifier};
use rustls_platform_verifier::BuilderVerifierExt as _;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::failure::{Distrust, Transport};

/// Whom a client's calls over `https` trust: the platform's roots, made at the first such call,
/// or a bundle's certificates, made when the client was given it. A trust that could not be made
/// is held as none.
#[derive(Clone, Default)]
pub(crate) struct Tls(Arc<OnceLock<Option<TlsConnector>>>);

impl fmt::Debug for Tls {
    /// Writes whether the trust is made yet, and nothing of it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let made = self.0.get().map(Option::is_some);
        formatter.debug_tuple("Tls").field(&made).finish()
    }
}

impl Tls {
    /// Returns the trust in the certificates of the PEM bundle `pem` alone.
    ///
    /// # Errors
    ///
    /// [`Untrustworthy`] where the bundle holds no certificate, or one that does not read.
    pub(crate) fn bundle(pem: &[u8]) -> Result<Self, Untrustworthy> {
        let mut roots = RootCertStore::empty();
        for certificate in CertificateDer::pem_slice_iter(pem) {
            let certificate =
                certificate.map_err(|error| Untrustworthy(format!("a certificate: {error}")))?;
            (roots.add(certificate))
                .map_err(|error| Untrustworthy(format!("a certificate: {error}")))?;
        }
        if roots.is_empty() {
            return Err(Untrustworthy("the bundle holds no certificate".to_owned()));
        }
        let config = builder()
            .map_err(|error| Untrustworthy(error.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(config));
        Ok(Self(Arc::new(OnceLock::from(Some(connector)))))
    }

    /// Returns what makes a handshake under the trust: the bundle's, or the platform's, made now
    /// where no call made it before.
    ///
    /// # Errors
    ///
    /// [`Transport::Untrusted`] with the cause [`Distrust::Certificate`] where the platform's
    /// trust cannot be made, as where its roots cannot be read: no certificate can be checked.
    pub(crate) fn connector(&self) -> Result<&TlsConnector, Transport> {
        (self.0.get_or_init(platform).as_ref()).ok_or(Transport::Untrusted {
            cause: Distrust::Certificate,
        })
    }
}

/// Returns what makes a handshake under the platform's roots, or none where they cannot be read.
fn platform() -> Option<TlsConnector> {
    let config = builder().ok()?.with_platform_verifier().ok()?;
    Some(TlsConnector::from(Arc::new(config.with_no_client_auth())))
}

/// Returns the start of a client's TLS: aws-lc-rs, and the versions it holds safe.
fn builder() -> Result<ConfigBuilder<ClientConfig, WantsVerifier>, rustls::Error> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions()
}

/// Returns `stream` once its handshake with the server whose host is `host` is done.
///
/// # Errors
///
/// [`Transport::Untrusted`]: with [`Distrust::Certificate`] where the server's certificate is not
/// one the trust holds for `host`, or `host` is no name a certificate holds; with
/// [`Distrust::Handshake`] where the handshake fails otherwise, as where the server speaks no TLS.
/// [`Transport::Unreached`] where the connection fails beneath the handshake.
pub(crate) async fn handshake(
    connector: &TlsConnector,
    host: &str,
    stream: TcpStream,
) -> Result<TlsStream<TcpStream>, Transport> {
    let name = (ServerName::try_from(host.to_owned())).map_err(|_| Transport::Untrusted {
        cause: Distrust::Certificate,
    })?;
    (connector.connect(name, stream).await).map_err(|error| failed(&error))
}

/// Returns how a handshake that failed with `error` failed.
fn failed(error: &io::Error) -> Transport {
    let said = (error.get_ref()).and_then(|inner| inner.downcast_ref::<rustls::Error>());
    match said {
        Some(
            rustls::Error::InvalidCertificate(_)
            | rustls::Error::NoCertificatesPresented
            | rustls::Error::UnsupportedNameType,
        ) => Transport::Untrusted {
            cause: Distrust::Certificate,
        },
        Some(_) => Transport::Untrusted {
            cause: Distrust::Handshake,
        },
        None => Transport::Unreached,
    }
}

/// Why a bundle of certificates cannot be trusted: it holds none, or one that does not read; in
/// the words of the reader that said so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untrustworthy(String);

impl fmt::Display for Untrustworthy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "A bundle of certificates is not taken: {}.",
            self.0
        )
    }
}

impl std::error::Error for Untrustworthy {}
