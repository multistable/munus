// SPDX-License-Identifier: Apache-2.0
//! `https`, for an egress that a caller secured: whom a server is trusted by ([`Trust`]), and the
//! handshake on the connection made to the address checked. The server's certificate chain is
//! verified against the trust, and its name against the URL's host, by rustls through aws-lc-rs,
//! the provider the workspace already builds, with TLS 1.2 beside 1.3. No client certificate is
//! offered.

use std::sync::Arc;

use rustls::pki_types::ServerName;
use rustls::pki_types::pem::PemObject as _;
use rustls::{ClientConfig, RootCertStore};
use rustls_platform_verifier::BuilderVerifierExt as _;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::Unanswered;

/// Whom a server reached over `https` is trusted by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trust {
    /// The roots the platform trusts, as its own TLS does.
    Platform,
    /// The certificates of this PEM bundle alone: an operator's own authority, or a test's.
    Bundle(Vec<u8>),
}

/// Why a trust could not be made: in its own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untrustworthy(pub String);

/// Returns what makes the handshake of a call over `https` under `trust`.
///
/// # Errors
///
/// [`Untrustworthy`] where the bundle holds no certificate, or one that does not read, or the
/// platform's roots cannot be read.
pub(crate) fn connector(trust: &Trust) -> Result<TlsConnector, Untrustworthy> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = (ClientConfig::builder_with_provider(provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| Untrustworthy(error.to_string()))?;
    let config = match trust {
        Trust::Platform => builder
            .with_platform_verifier()
            .map_err(|error| Untrustworthy(error.to_string()))?
            .with_no_client_auth(),
        Trust::Bundle(pem) => {
            let mut roots = RootCertStore::empty();
            for certificate in rustls::pki_types::CertificateDer::pem_slice_iter(pem) {
                let certificate = certificate
                    .map_err(|error| Untrustworthy(format!("a certificate: {error}")))?;
                roots
                    .add(certificate)
                    .map_err(|error| Untrustworthy(format!("a certificate: {error}")))?;
            }
            if roots.is_empty() {
                return Err(Untrustworthy("the bundle holds no certificate".to_owned()));
            }
            builder.with_root_certificates(roots).with_no_client_auth()
        }
    };
    Ok(TlsConnector::from(Arc::new(config)))
}

/// Returns `stream` once its handshake with the server named `host` is done.
///
/// # Errors
///
/// [`Unanswered::Address`] where `host` is no name a certificate can hold; [`Unanswered::Untrusted`]
/// where the handshake fails: the server's certificate is not one the trust holds for `host`, or
/// it speaks no TLS that both ends do.
pub(crate) async fn handshake(
    connector: &TlsConnector,
    host: &str,
    stream: TcpStream,
) -> Result<TlsStream<TcpStream>, Unanswered> {
    let name = (ServerName::try_from(host.to_owned()))
        .map_err(|_| Unanswered::Address("a host no certificate can name".to_owned()))?;
    (connector.connect(name, stream).await).map_err(|_| Unanswered::Untrusted)
}
