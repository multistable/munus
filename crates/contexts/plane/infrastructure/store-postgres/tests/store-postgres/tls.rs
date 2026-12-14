// SPDX-License-Identifier: Apache-2.0
//! TLS, against servers of the tests' own: a CA and the certificates it signs, made by each run
//! with `rcgen`, and a TLS server on `127.0.0.1` in front of the Postgres that
//! `MUNUS_TEST_POSTGRES_URL` names, which answers a connection's request for TLS, makes the
//! handshake with its certificate, and relays what follows to that Postgres. The tests' Postgres
//! itself speaks no TLS, so it is the server that speaks none.
//!
//! A step's clauses of the suite run over TLS here in every run, through the server whose
//! certificate the bundle signs ([`Fixture::verified`]); the whole suite runs so where
//! `MUNUS_TEST_POSTGRES_TLS` is set (`factory::TLS`). Each test, and each factory over TLS, makes a
//! fixture of its own.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use munus_store_postgres::{Schema, Unopened};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair, date_time_ymd,
};
use rustls::ServerConfig;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_postgres::config::Host;
use tokio_rustls::TlsAcceptor;

use crate::factory::{Schemas, connected, emptied, named, runtime, url};

/// A connection's request for TLS: its length, 8, then the code 80877103.
const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f];

/// What a test's TLS shares: the bundles, the servers in front of the tests' Postgres, and the
/// parts of its address that each address over TLS keeps.
pub struct Fixture {
    /// A bundle holding the fixture's CA alone.
    bundle: PathBuf,
    /// A bundle holding another CA, which signed none of the servers' certificates.
    other: PathBuf,
    /// The port of the server whose certificate the CA signed for `127.0.0.1`.
    verified: u16,
    /// The port of the server whose certificate the CA signed for `localhost` alone.
    misnamed: u16,
    /// The port of the server whose certificate, for `127.0.0.1`, expired in 2001.
    expired: u16,
    /// The port of the server whose certificate, for `127.0.0.1`, is valid from 2999.
    early: u16,
    /// The user the tests' address names.
    user: String,
    /// The database the tests' address names.
    database: String,
}

impl Fixture {
    /// Returns a fixture of its own: its CA and another, both bundles written under the target's
    /// folder for tests, and both servers listening.
    pub fn new() -> Self {
        let ca = authority("munus test CA");
        let other = authority("munus other CA");
        let address: tokio_postgres::Config = url().parse().unwrap();
        let upstream = upstream(&address);
        let verified = serve(&ca, &signed("127.0.0.1", None), upstream);
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("tls-{}-{verified}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let bundle = folder.join("ca.pem");
        std::fs::write(&bundle, ca.pem()).unwrap();
        let other_bundle = folder.join("other.pem");
        std::fs::write(&other_bundle, other.pem()).unwrap();
        Self {
            bundle,
            other: other_bundle,
            verified,
            misnamed: serve(&ca, &signed("localhost", None), upstream),
            expired: serve(&ca, &signed("127.0.0.1", Some((2000, 2001))), upstream),
            early: serve(&ca, &signed("127.0.0.1", Some((2999, 3000))), upstream),
            user: address.get_user().unwrap_or_default().to_owned(),
            database: address.get_dbname().unwrap_or_default().to_owned(),
        }
    }

    /// Returns the address of the tests' database at `port` of `127.0.0.1`, over TLS as
    /// `verify-full` with the bundle `bundle`.
    fn over(&self, port: u16, bundle: &Path) -> String {
        let bundle = utf8_percent_encode(&bundle.to_string_lossy(), NON_ALPHANUMERIC).to_string();
        format!(
            "postgresql://{}@127.0.0.1:{port}/{}?sslmode=verify-full&sslrootcert={bundle}",
            self.user, self.database
        )
    }

    /// Returns the address of the tests' database through the server whose certificate the
    /// fixture's CA signed for `127.0.0.1`, over TLS as `verify-full` with that CA's bundle: the
    /// address the suite's places are opened at.
    pub fn verified(&self) -> String {
        self.over(self.verified, &self.bundle)
    }
}

/// Returns a CA of its own, named `name`.
fn authority(name: &str) -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name.push(DnType::CommonName, name);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// Returns the address of the Postgres that the tests' address names.
pub fn upstream(address: &tokio_postgres::Config) -> SocketAddr {
    let host = match address.get_hosts().first() {
        Some(Host::Tcp(host)) => host.clone(),
        _ => "127.0.0.1".to_owned(),
    };
    let port = address.get_ports().first().copied().unwrap_or(5432);
    format!("{host}:{port}").parse().unwrap()
}

/// Returns the parameters of a server's certificate for `name`, valid from the first of January
/// of one year to that of the other where `years` gives them, and as rcgen's default otherwise.
fn signed(name: &str, years: Option<(i32, i32)>) -> CertificateParams {
    let mut params = CertificateParams::new(vec![name.to_owned()]).unwrap();
    if let Some((from, to)) = years {
        params.not_before = date_time_ymd(from, 1, 1);
        params.not_after = date_time_ymd(to, 1, 1);
    }
    params
}

/// Starts a TLS server on `127.0.0.1` in front of `upstream`, on a thread of its own, its
/// certificate of `params` signed by `ca`, and returns its port. It answers a request for TLS,
/// makes the handshake, then relays both ways; a connection that asks for no TLS is closed.
fn serve(
    ca: &CertifiedIssuer<'static, KeyPair>,
    params: &CertificateParams,
    upstream: SocketAddr,
) -> u16 {
    let key = KeyPair::generate().unwrap();
    let certificate = params.signed_by(&key, ca).unwrap();
    let chain = vec![certificate.der().clone(), ca.der().clone()];
    let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let config = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(chain, private)
    .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        runtime().block_on(async move {
            let listener = TcpListener::from_std(listener).unwrap();
            while let Ok((socket, _)) = listener.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move { drop(relayed(socket, acceptor, upstream).await) });
            }
        });
    });
    port
}

/// Answers one connection: TLS where it asks for it, then everything relayed to `upstream`.
async fn relayed(
    mut socket: TcpStream,
    acceptor: TlsAcceptor,
    upstream: SocketAddr,
) -> std::io::Result<()> {
    let mut request = [0; 8];
    socket.read_exact(&mut request).await?;
    if request != SSL_REQUEST {
        return Ok(());
    }
    socket.write_all(b"S").await?;
    let mut tls = acceptor.accept(socket).await?;
    let mut server = TcpStream::connect(upstream).await?;
    tokio::io::copy_bidirectional(&mut tls, &mut server).await?;
    Ok(())
}

/// Returns what a new store in a schema of its own under `word` answers at `address`.
async fn made(word: &str, address: &str) -> Result<Schema, Unopened> {
    let name = named(word, 0);
    emptied(&connected().await, &name).await;
    Schema::new(address, &name).await
}

/// A store opens over TLS where the server's certificate chains to the bundle for the host the
/// address names, and its handle answers the store's time.
///
/// Scenario: a new store at the address of the server whose certificate the run's CA signed for
/// `127.0.0.1`, as `verify-full` with that CA's bundle; then a handle on it.
///
/// Expected behavior:
/// - the store is made, and the handle answers a time.
#[test]
fn a_store_opens_over_tls_verified_against_its_bundle() {
    runtime().block_on(async {
        let place = made("tls opened", &Fixture::new().verified())
            .await
            .unwrap();
        let store = place.open().await.unwrap();
        assert!(store::Ledger::time(&store).await.is_ok());
    });
}

/// A server that cannot be trusted is refused, each for its cause: a certificate the bundle does
/// not sign, one for another host, and no TLS at all.
///
/// Scenario: a new store over TLS as `verify-full` at three addresses: the verified server with
/// another CA's bundle; the server whose certificate is for `localhost` alone, at `127.0.0.1`,
/// with the run's CA; and the tests' Postgres itself, which speaks no TLS, with the run's CA.
///
/// Expected behavior:
/// - each is refused `Unopened::Untrusted`, naming the bundle given;
/// - its cause is, in order, that the certificate chains to no certificate of the bundle, that it
///   is not for the host the address names, and that the server speaks no TLS.
#[test]
fn a_server_that_cannot_be_trusted_is_refused_for_its_cause() {
    let fixture = Fixture::new();
    let address: tokio_postgres::Config = url().parse().unwrap();
    let plain = upstream(&address).port();
    let cases = [
        (
            "tls unknown",
            fixture.over(fixture.verified, &fixture.other),
            &fixture.other,
            "chains to no certificate of the CA bundle",
        ),
        (
            "tls misnamed",
            fixture.over(fixture.misnamed, &fixture.bundle),
            &fixture.bundle,
            "not for the host the address names",
        ),
        (
            "tls plain",
            fixture.over(plain, &fixture.bundle),
            &fixture.bundle,
            "the server speaks no TLS",
        ),
    ];
    runtime().block_on(async {
        for (word, address, bundle, cause) in cases {
            let refused = made(word, &address).await.unwrap_err();
            let Unopened::Untrusted {
                bundle: named,
                cause: found,
            } = &refused
            else {
                panic!("{word}: {refused:?}");
            };
            assert_eq!(named, &bundle.to_string_lossy(), "{word}");
            assert!(found.contains(cause), "{word}: {found}");
        }
    });
}

/// A certificate outside the time it is valid in is refused, whether it has expired or is not
/// valid yet; one in date, from the same CA for the same host, opens.
///
/// Scenario: a new store over TLS as `verify-full` with the run's CA, at the server whose
/// certificate for `127.0.0.1` was valid from 2000 to 2001, at the one whose certificate is valid
/// from 2999 to 3000, then at the one whose certificate is in date.
///
/// Expected behavior:
/// - each of the first two is refused `Unopened::Untrusted`, naming the bundle, its cause that the
///   certificate is outside the time it is valid in;
/// - the third is made.
#[test]
fn a_certificate_outside_its_time_is_refused() {
    let fixture = Fixture::new();
    runtime().block_on(async {
        for (word, port) in [
            ("tls expired", fixture.expired),
            ("tls early", fixture.early),
        ] {
            let refused = made(word, &fixture.over(port, &fixture.bundle))
                .await
                .unwrap_err();
            let Unopened::Untrusted { bundle, cause } = &refused else {
                panic!("{word}: {refused:?}");
            };
            assert_eq!(bundle, &fixture.bundle.to_string_lossy(), "{word}");
            assert!(
                cause.contains("outside the time it is valid in"),
                "{word}: {cause}"
            );
        }
        assert!(made("tls in date", &fixture.verified()).await.is_ok());
    });
}

/// A bundle that cannot be read, or that holds no certificate, is refused before any connection.
///
/// Scenario: a new store as `verify-full` at the verified server, with a bundle at a path where
/// nothing is, then with a bundle that holds text and no certificate.
///
/// Expected behavior:
/// - each is refused `Unopened::Roots`, naming the bundle; the second's reason is that it holds no
///   certificate.
#[test]
fn a_bundle_that_cannot_be_read_or_holds_no_certificate_is_refused() {
    let fixture = Fixture::new();
    let missing = fixture.bundle.with_file_name("missing.pem");
    let empty = fixture.bundle.with_file_name("empty.pem");
    std::fs::write(&empty, "no certificate here\n").unwrap();
    runtime().block_on(async {
        for (word, bundle) in [("tls missing", &missing), ("tls empty", &empty)] {
            let refused = made(word, &fixture.over(fixture.verified, bundle))
                .await
                .unwrap_err();
            let Unopened::Roots { bundle: named, why } = &refused else {
                panic!("{word}: {refused:?}");
            };
            assert_eq!(named, &bundle.to_string_lossy(), "{word}");
            if word == "tls empty" {
                assert_eq!(why, "it holds no certificate");
            }
        }
    });
}

/// A step's clauses of the storage suite hold over TLS, as they do without it.
///
/// Scenario: three clauses of the suite's group of a step, each on a factory whose places are
/// opened over TLS through the server whose certificate the fixture's CA signed for `127.0.0.1`:
/// spaces are ordered apart, a step lands whole or not at all, and a commit on a moved head is
/// refused.
///
/// Expected behavior:
/// - each holds.
#[test]
fn a_step_s_clauses_hold_over_tls() {
    use store_suite::Ran;
    use store_suite::ledger::{self, Clause};

    for (count, clause) in [
        Clause::SpacesAreOrderedApart,
        Clause::AStepLandsWholeOrNotAtAll,
        Clause::ACommitOnAMovedHeadIsRefused,
    ]
    .into_iter()
    .enumerate()
    {
        let factory = Schemas::over_tls(format!("tls step {count}"));
        let ran = runtime().block_on(ledger::run(clause, &factory));
        assert_eq!(ran, Ok(Ran::Held), "{clause:?}");
    }
}
