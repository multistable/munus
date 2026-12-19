// SPDX-License-Identifier: Apache-2.0
//! TLS: what the address says of it, and how a connection verifies its server.
//!
//! The address is read by `postgres_address`, as the settings' check reads it, so that the two
//! never read one address two ways: a key given twice, after decoding and case, is refused, as is
//! a key the store does not read and a password. It names TLS as libpq does, in either form:
//! `sslmode=verify-full`, with `sslrootcert` naming a PEM bundle of CA certificates; or
//! `sslmode=disable`, or no `sslmode`, for none. The store speaks TLS as `verify-full` alone: the
//! server's certificate chain is verified against the bundle's own certificates, the only roots,
//! never the system's or any built in, and its name against the host the address names. A weaker
//! mode (`allow`, `prefer`, `require`, `verify-ca`), `verify-full` with no bundle, and the bundle
//! `system` are each refused, since each would trust a server that the store cannot check as
//! `verify-full` does.
//!
//! A connection with TLS asks for it and requires it: a server that speaks none is refused, never
//! spoken to in plain. The handshake is rustls's, through the provider the workspace already
//! builds, aws-lc-rs. Channel binding is not offered: SCRAM is spoken without it.

use std::fmt;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};
use tokio_postgres::{Config, Socket};
use tokio_rustls::TlsConnector;

use crate::unopened::Unopened;

/// What a connection speaks to its server over.
#[derive(Clone)]
pub(crate) enum Transport {
    /// No TLS, as the address names none, or names `sslmode=disable`.
    Plain,
    /// TLS, required, the server verified as `verify-full` against the bundle's roots alone.
    Verified(Verifying),
}

impl fmt::Debug for Transport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain => formatter.write_str("Plain"),
            Self::Verified(verifying) => {
                write!(formatter, "Verified({})", verifying.bundle)
            }
        }
    }
}

/// The TLS of a connection that verifies its server: rustls's configuration, its roots the
/// bundle's alone, and the bundle's path, which a refusal names.
#[derive(Clone)]
pub(crate) struct Verifying {
    /// rustls's configuration of a client.
    config: Arc<ClientConfig>,
    /// The bundle's path, as the address names it.
    pub(crate) bundle: String,
}

/// Returns the address `url`, read by `postgres_address::read` as every reader of it reads it, with
/// its TLS read out of it, as the driver reads an address, and what a connection speaks over.
///
/// # Errors
///
/// [`Unopened::Unread`] where the address does not read: a key given twice, one the store does
/// not read, or a password; [`Unopened::Address`] where the address names TLS the store does not
/// speak: a mode but `verify-full` or `disable`, `verify-full` with no bundle, or the bundle
/// `system`; [`Unopened::Roots`] where the bundle cannot be read or holds no certificate;
/// [`Unopened::Store`] where the driver refuses the rest of the address.
pub(crate) fn read(url: &str) -> Result<(Config, Transport), Unopened> {
    let address = postgres_address::read(url).map_err(|unread| Unopened::Unread {
        why: unread.words(),
    })?;
    let (mode, bundle) = (address.get("sslmode"), address.get("sslrootcert"));
    let mut config: Config = (address.written(&["sslmode", "sslrootcert"]).parse())
        .map_err(|failure| Unopened::Store(crate::fault::fault(failure)))?;
    let transport = match (mode, bundle) {
        (None | Some("disable"), None) => Transport::Plain,
        (None | Some("disable"), Some(_)) => {
            return Err(address_refused(
                "the address names `sslrootcert` with no TLS: name `sslmode=verify-full` beside it, so that the server is verified against that bundle",
            ));
        }
        (Some("verify-full"), Some("system")) => {
            return Err(address_refused(
                "the address names `sslrootcert=system`, the system's roots, and the store trusts the roots of the CA bundle it is given alone: name that bundle's path",
            ));
        }
        (Some("verify-full"), Some(bundle)) => {
            let pem = std::fs::read(bundle).map_err(|failure| Unopened::Roots {
                bundle: bundle.to_owned(),
                why: failure.to_string(),
            })?;
            config.ssl_mode(tokio_postgres::config::SslMode::Require);
            Transport::Verified(Verifying::of(&pem, bundle.to_owned())?)
        }
        (Some("verify-full"), None) => {
            return Err(address_refused(
                "the address names `sslmode=verify-full` with no `sslrootcert`: name the CA bundle the server's certificate is verified against",
            ));
        }
        (Some(mode), _) => {
            return Err(address_refused(&format!(
                "the address names `sslmode={mode}`, and the store speaks TLS as `verify-full` alone, which verifies the server's certificate chain and its name: name `sslmode=verify-full`, with the server's CA bundle in `sslrootcert`"
            )));
        }
    };
    Ok((config, transport))
}

/// Returns the refusal of an address that names TLS the store does not speak, for `why`.
fn address_refused(why: &str) -> Unopened {
    Unopened::Address {
        why: why.to_owned(),
    }
}

impl Verifying {
    /// Returns the TLS that verifies a server against the certificates of the PEM bundle `pem`,
    /// read from `bundle`, as its only roots.
    ///
    /// # Errors
    ///
    /// [`Unopened::Roots`] where the bundle holds no certificate, or one that is not read as one.
    pub(crate) fn of(pem: &[u8], bundle: String) -> Result<Self, Unopened> {
        let roots = roots(pem).map_err(|why| Unopened::Roots {
            bundle: bundle.clone(),
            why,
        })?;
        let config = ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|failure| Unopened::Roots {
            bundle: bundle.clone(),
            why: failure.to_string(),
        })?
        .with_root_certificates(roots)
        .with_no_client_auth();
        Ok(Self {
            config: Arc::new(config),
            bundle,
        })
    }
}

/// Returns the roots that the PEM bundle `pem` holds, its certificates and no other.
///
/// # Errors
///
/// Why, where the bundle holds no certificate, or one that is not read as one.
pub(crate) fn roots(pem: &[u8]) -> Result<RootCertStore, String> {
    let mut roots = RootCertStore::empty();
    for certificate in CertificateDer::pem_slice_iter(pem) {
        let certificate = certificate.map_err(|failure| failure.to_string())?;
        roots
            .add(certificate)
            .map_err(|failure| failure.to_string())?;
    }
    if roots.is_empty() {
        return Err("it holds no certificate".to_owned());
    }
    Ok(roots)
}

impl MakeTlsConnect<Socket> for Verifying {
    type Stream = Stream;
    type TlsConnect = Connecting;
    type Error = io::Error;

    fn make_tls_connect(&mut self, domain: &str) -> Result<Connecting, io::Error> {
        let name = ServerName::try_from(domain.to_owned())
            .map_err(|failure| io::Error::new(io::ErrorKind::InvalidInput, failure))?;
        Ok(Connecting {
            connector: TlsConnector::from(Arc::clone(&self.config)),
            name,
        })
    }
}

/// One connection's handshake: the connector, and the name its server's certificate must hold.
pub(crate) struct Connecting {
    /// rustls's connector.
    connector: TlsConnector,
    /// The host the address names, which the certificate must be for.
    name: ServerName<'static>,
}

impl TlsConnect<Socket> for Connecting {
    type Stream = Stream;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<Stream>> + Send>>;

    fn connect(self, socket: Socket) -> Self::Future {
        Box::pin(async move {
            let stream = self.connector.connect(self.name, socket).await?;
            Ok(Stream(stream))
        })
    }
}

/// A connection's stream once its handshake verified the server.
pub(crate) struct Stream(tokio_rustls::client::TlsStream<Socket>);

impl AsyncRead for Stream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(context, buffer)
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(context, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(context)
    }
}

impl TlsStream for Stream {
    fn channel_binding(&self) -> ChannelBinding {
        ChannelBinding::none()
    }
}

/// Returns why a connection that asked for TLS failed, where TLS is why: the server speaks none,
/// or its certificate did not verify; none where the failure is another's.
pub(crate) fn untrusted(failure: &tokio_postgres::Error) -> Option<String> {
    let mut source = std::error::Error::source(failure);
    while let Some(cause) = source {
        // An error of input and output holds rustls's refusal as its own, which its `source`
        // passes over: it is read through `get_ref`.
        let held = (cause.downcast_ref::<io::Error>())
            .and_then(io::Error::get_ref)
            .and_then(|inner| inner.downcast_ref::<rustls::Error>());
        if let Some(rustls) = held.or_else(|| cause.downcast_ref::<rustls::Error>()) {
            return Some(said(rustls));
        }
        if cause.to_string().contains("does not support TLS") {
            return Some("the server speaks no TLS".to_owned());
        }
        source = cause.source();
    }
    None
}

/// Returns what rustls's refusal of a handshake means for the store, in words: its three causes
/// that a person mends, and rustls's own words for any other.
fn said(error: &rustls::Error) -> String {
    use rustls::CertificateError::{
        Expired, ExpiredContext, NotValidForName, NotValidForNameContext, NotValidYet,
        NotValidYetContext, UnknownIssuer,
    };
    use rustls::Error::InvalidCertificate;
    if matches!(error, InvalidCertificate(UnknownIssuer)) {
        "its certificate chains to no certificate of the CA bundle".to_owned()
    } else if matches!(
        error,
        InvalidCertificate(NotValidForName | NotValidForNameContext { .. })
    ) {
        "its certificate is not for the host the address names".to_owned()
    } else if matches!(
        error,
        InvalidCertificate(
            Expired | ExpiredContext { .. } | NotValidYet | NotValidYetContext { .. }
        )
    ) {
        "its certificate is outside the time it is valid in".to_owned()
    } else {
        format!("its handshake failed: {error}")
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};

    use super::{Transport, read, roots};
    use crate::unopened::Unopened;

    /// Returns the PEM of a CA of its own.
    fn authority() -> String {
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params
            .self_signed(&KeyPair::generate().unwrap())
            .unwrap()
            .pem()
    }

    /// The roots are the bundle's certificates, and no other: none of the system's, none built in.
    ///
    /// Scenario: a bundle of two CAs made by the test; then a bundle that holds text alone.
    ///
    /// Expected behavior:
    /// - the first's roots are two, the bundle's;
    /// - the second is refused, as holding no certificate.
    #[test]
    fn the_roots_are_the_bundle_s_certificates_alone() {
        let bundle = format!("{}{}", authority(), authority());

        assert_eq!(roots(bundle.as_bytes()).unwrap().len(), 2);
        assert_eq!(
            roots(b"no certificate here\n").err().as_deref(),
            Some("it holds no certificate")
        );
    }

    /// An address's `tcp_user_timeout` is in milliseconds, as libpq reads it.
    ///
    /// Scenario: the address `postgresql://munus@127.0.0.1:5432/munus` with
    /// `tcp_user_timeout=30000`, and the address `host=127.0.0.1 tcp_user_timeout=30000`.
    ///
    /// Expected behavior:
    /// - the driver is given 30 seconds by each.
    #[test]
    fn an_address_s_tcp_user_timeout_is_in_milliseconds() {
        for url in [
            "postgresql://munus@127.0.0.1:5432/munus?tcp_user_timeout=30000",
            "host=127.0.0.1 tcp_user_timeout=30000",
        ] {
            let (config, _) = read(url).unwrap();
            assert_eq!(
                config.get_tcp_user_timeout(),
                Some(&Duration::from_secs(30)),
                "{url}"
            );
        }
    }

    /// The store refuses an address exactly where the driver would read a password from it, and
    /// reads one that holds none, though an `@` stands in its query, its database's name or its
    /// bundle's path: the driver takes a URI's user's part to its first `@`, and the store hands
    /// it the head as given and the query encoded.
    ///
    /// Scenario: a password the run makes in the user's part, its halves around a `?`, a `#`, an
    /// `@` and a `/` in turn; an empty password; a host and port with no user before the database
    /// `mu@nus`; then a host and port with no user before `?user=me@corp`; an IPv6 host and port
    /// before `?application_name=a@b`; the user `munus` before the database `mu@nus`; and
    /// `?application_name=me@corp` after that user.
    ///
    /// Expected behavior:
    /// - the driver reads a password from each of the first seven as written, and the store refuses
    ///   each as `Unopened::Unread`, naming a password;
    /// - the store reads each of the last four, and the driver, given what the store hands it, reads
    ///   no password from any, the user `me@corp`, the database `mu@nus` and the application
    ///   `me@corp` among what it reads.
    #[test]
    fn the_store_refuses_an_address_exactly_where_the_driver_reads_a_password() {
        let halved = |mark: &str| ["planted", "word"].join(mark);
        let mut taking: Vec<String> = ["?", "#", "@", "/"]
            .iter()
            .map(|mark| format!("postgresql://munus:{}@127.0.0.1:5432/munus", halved(mark)))
            .collect();
        taking.push("postgresql://munus:@127.0.0.1:5432/munus".to_owned());
        taking.push(format!(
            "postgresql://munus:{}@127.0.0.1:5432/munus",
            halved("-")
        ));
        taking.push("postgresql://127.0.0.1:5432/mu@nus".to_owned());
        let holding = [
            "postgresql://127.0.0.1:5432/munus?user=me@corp",
            "postgresql://[::1]:5432/munus?application_name=a@b",
            "postgresql://munus@127.0.0.1:5432/mu@nus",
            "postgresql://munus@127.0.0.1:5432/munus?application_name=me@corp",
        ];

        let driven: Vec<bool> = (taking.iter())
            .map(|url| {
                (url.parse::<tokio_postgres::Config>())
                    .is_ok_and(|config| config.get_password().is_some())
            })
            .collect();
        let refused: Vec<String> = (taking.iter())
            .map(|url| match read(url) {
                Err(Unopened::Unread { why }) => why,
                Ok(_) | Err(_) => "read".to_owned(),
            })
            .collect();
        let configs: Vec<tokio_postgres::Config> =
            (holding.iter()).map(|url| read(url).unwrap().0).collect();
        let passwords: Vec<Option<&[u8]>> = (configs.iter())
            .map(tokio_postgres::Config::get_password)
            .collect();
        let named = |name: Option<&str>| name.map(str::to_owned);
        let read: Vec<[Option<String>; 3]> = (configs.iter())
            .map(|config| {
                let application = named(config.get_application_name());
                [
                    named(config.get_user()),
                    named(config.get_dbname()),
                    application,
                ]
            })
            .collect();

        assert_eq!(driven, vec![true; 7]);
        assert!(
            refused.iter().all(|why| why.contains("holds a password")),
            "{refused:?}"
        );
        assert_eq!(passwords, vec![None; 4]);
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            read,
            [
                [some("me@corp"), some("munus"), None],
                [None, some("munus"), some("a@b")],
                [some("munus"), some("mu@nus"), None],
                [some("munus"), some("munus"), some("me@corp")],
            ]
        );
    }

    /// An address names TLS the store speaks, or is refused before any file is read: no
    /// `sslmode`, or `disable`, is no TLS; a weaker mode, `verify-full` with no bundle, the
    /// bundle `system`, and a bundle with no TLS, are each refused, in either form; and an address
    /// that gives `sslmode` twice, or holds a password, does not read.
    ///
    /// Scenario: the address `postgresql://munus@127.0.0.1:5432/munus` with no query, with
    /// `sslmode=disable` and `application_name=munus`, and then with each of: `sslmode=require`,
    /// `sslmode=prefer`, `sslmode=verify-ca`, `sslmode=allow`, `sslmode=verify-full` alone,
    /// `sslmode=verify-full&sslrootcert=system`, `sslrootcert=ca.pem` alone; the address
    /// `host=127.0.0.1 sslmode=verify-full`; then `sslmode=verify-full&SSLMODE=disable`, and
    /// a password the run makes as `password=`.
    ///
    /// Expected behavior:
    /// - the first two are no TLS, the second keeping `application_name`;
    /// - each of the next eight is `Unopened::Address`, its words naming, in order,
    ///   `sslmode=require`, `sslmode=prefer`, `sslmode=verify-ca`, `sslmode=allow`, the missing
    ///   `sslrootcert`, `sslrootcert=system`, `sslrootcert` with no TLS, and the missing
    ///   `sslrootcert` of the form `key=value`;
    /// - the last two are `Unopened::Unread`, naming `sslmode` given twice and the password.
    #[test]
    fn an_address_names_tls_the_store_speaks_or_is_refused() {
        let at = "postgresql://munus@127.0.0.1:5432/munus";
        let planted = ["planted", "word"].join("-");
        let plain = |url: &str| matches!(read(url), Ok((_, Transport::Plain)));
        let (kept, _) = read(&format!("{at}?sslmode=disable&application_name=munus")).unwrap();
        let refused = [
            (format!("{at}?sslmode=require"), "`sslmode=require`"),
            (format!("{at}?sslmode=prefer"), "`sslmode=prefer`"),
            (format!("{at}?sslmode=verify-ca"), "`sslmode=verify-ca`"),
            (format!("{at}?sslmode=allow"), "`sslmode=allow`"),
            (format!("{at}?sslmode=verify-full"), "no `sslrootcert`"),
            (
                format!("{at}?sslmode=verify-full&sslrootcert=system"),
                "`sslrootcert=system`",
            ),
            (format!("{at}?sslrootcert=ca.pem"), "with no TLS"),
            (
                "host=127.0.0.1 sslmode=verify-full".to_owned(),
                "no `sslrootcert`",
            ),
        ];
        let unread = [
            (
                format!("{at}?sslmode=verify-full&SSLMODE=disable"),
                "`sslmode` twice",
            ),
            (format!("{at}?password={planted}"), "a password"),
        ];

        assert!(plain(at));
        assert_eq!(kept.get_application_name(), Some("munus"));
        for (url, words) in refused {
            let Err(Unopened::Address { why }) = read(&url) else {
                panic!("{url}");
            };
            assert!(why.contains(words), "{url}: {why}");
        }
        for (url, words) in unread {
            let Err(Unopened::Unread { why }) = read(&url) else {
                panic!("{url}");
            };
            assert!(
                why.contains(words) && !why.contains(&planted),
                "{url}: {why}"
            );
        }
    }
}
