// SPDX-License-Identifier: Apache-2.0
//! A server written `https`, called over TLS: trusted by a bundle its certificate is signed under,
//! where a read, an act and a wait each answer as over `http`; and not trusted, by another
//! authority, for another name, or where it speaks no TLS, each tried once and nothing sent. A
//! bundle that holds no certificate is refused when the client is given it.
//!
//! No test reads the platform's roots: each trusts a bundle made by its own run.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use munus_client::{Class, Client, Distrust, Server, Transport};
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use wire::Waited;

use crate::given::{TOKEN, WAITED, act, principal, read, receipt, shape, space, written};
use crate::scripted::{Scripted, Step};

/// A certificate authority made for one test run.
fn authority() -> CertifiedIssuer<'static, KeyPair> {
    let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// What a TLS server presents: a certificate for `name`, signed by `authority`.
fn presenting(authority: &CertifiedIssuer<'static, KeyPair>, name: &str) -> Arc<ServerConfig> {
    let key = KeyPair::generate().unwrap();
    let params = CertificateParams::new(vec![name.to_owned()]).unwrap();
    let certificate = params.signed_by(&key, authority).unwrap();
    let chain: Vec<CertificateDer<'static>> = vec![certificate.der().clone()];
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = (ServerConfig::builder_with_provider(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .unwrap();
    Arc::new(config)
}

/// A client of `address` written `https`, trusting the PEM bundle `pem`, whose calls are cut 5 s
/// after their first attempt, pausing at most a millisecond between attempts.
fn client(address: SocketAddr, pem: &[u8]) -> Client {
    client_of(&address.to_string(), pem)
}

/// A client of `authority`, a host and a port, written `https`, as [`client`] is.
fn client_of(authority: &str, pem: &[u8]) -> Client {
    let server: Server = format!("https://{authority}").parse().unwrap();
    Client::new(server, TOKEN, &principal())
        .unwrap()
        .trusting(pem)
        .unwrap()
        .backoff(Duration::from_millis(1), Duration::from_millis(4))
        .deadline(Duration::from_secs(5))
}

/// A server written `https` and trusted by the client's bundle answers a read, an act and a wait
/// as a server written `http` does.
///
/// Scenario: a scripted server over TLS on 127.0.0.1, its certificate for `127.0.0.1` signed by an
/// authority of the test's own, answering in turn the act's receipt, what a read sees and a wait
/// on a task that has ended; a client trusting that authority sends the act `a1`, reads the task
/// `t1` and waits 60 seconds on it.
///
/// Expected behavior:
/// - each call answers the shape it was answered with;
/// - the server heard the three requests, each on a connection of its own, in that order.
#[test]
fn a_trusted_server_over_https_answers_a_read_an_act_and_a_wait_as_over_http() {
    let ca = authority();
    let seen = r#"{"task":{"position":"waiting","unattended":true}}"#;
    let server = Scripted::secured(
        presenting(&ca, "127.0.0.1"),
        vec![
            Step::Answer(200, written(&receipt())),
            Step::Answer(200, seen.to_owned()),
            Step::Answer(200, WAITED.to_owned()),
        ],
    );
    let client = client(server.address(), ca.pem().as_bytes());

    let acted = client.act(&space(), &act());
    let looked = client.read(&space(), &read());
    let waited = client.wait(&space(), &read(), 60);

    assert_eq!(acted, Ok(receipt()));
    assert_eq!(looked, Ok(shape(seen)));
    assert_eq!(waited, Ok(shape::<Waited>(WAITED)));
    let lines: Vec<String> = (0..3).map(|_| server.heard().line).collect();
    assert_eq!(
        lines,
        [
            "POST /v1/spaces/dev/acts HTTP/1.1",
            "POST /v1/spaces/dev/reads HTTP/1.1",
            "POST /v1/spaces/dev/waits?seconds=60 HTTP/1.1",
        ]
    );
    assert_eq!(server.taken(), 3);
}

/// A server whose certificate the client's bundle does not hold for its host is not trusted: the
/// act ends `Untrusted` with the cause `certificate`, after one connection, with nothing sent and
/// nothing landed.
///
/// Scenario: two scripted servers over TLS on 127.0.0.1 that would answer the act's receipt: the
/// first presents a certificate for `127.0.0.1` signed by another authority than the client
/// trusts, the second one for `munus.example` signed by the authority it trusts. The client sends
/// the act `a1` to each.
///
/// Expected behavior:
/// - each act fails `Untrusted`, `certificate`;
/// - neither may have landed, and neither hands back a retry;
/// - each server took one connection and heard no request.
#[test]
fn a_server_not_trusted_for_its_host_is_tried_once_and_nothing_is_sent() {
    let ca = authority();
    let another = Scripted::secured(
        presenting(&authority(), "127.0.0.1"),
        vec![Step::Answer(200, written(&receipt()))],
    );
    let misnamed = Scripted::secured(
        presenting(&ca, "munus.example"),
        vec![Step::Answer(200, written(&receipt()))],
    );

    let failures = [&another, &misnamed].map(|server| {
        (client(server.address(), ca.pem().as_bytes()).act(&space(), &act())).unwrap_err()
    });

    let untrusted = Class::Transport(Transport::Untrusted {
        cause: Distrust::Certificate,
    });
    for failure in &failures {
        assert_eq!(
            (failure.class(), failure.may_have_landed(), failure.retry()),
            (&untrusted, false, None),
            "{failure:?}"
        );
    }
    assert_eq!(
        [another.taken(), misnamed.taken()],
        [1, 1],
        "one connection each"
    );
    assert_eq!([another.rest().len(), misnamed.rest().len()], [0, 0]);
}

/// A server written by its name is trusted for the name as written, not for the address it resolves
/// to: a certificate for `127.0.0.1` alone does not answer for `localhost`, and one for
/// `localhost` does.
///
/// Scenario: two scripted servers over TLS on 127.0.0.1 that would answer the act's receipt, their
/// certificates signed by the authority the client trusts: the first for `127.0.0.1` alone, the
/// second for `localhost`. The client sends the act `a1` to each as `https://localhost:<port>`.
/// `localhost` may resolve to `::1` first, where nothing of the test listens: the client then
/// tries 127.0.0.1, so the servers count only the connections that reach them.
///
/// Expected behavior:
/// - the first act fails `Untrusted`, `certificate`, after one connection, with nothing sent;
/// - the second is answered its receipt.
#[test]
fn a_server_written_by_its_name_is_trusted_for_the_name_as_written() {
    let ca = authority();
    let addressed = Scripted::secured(
        presenting(&ca, "127.0.0.1"),
        vec![Step::Answer(200, written(&receipt()))],
    );
    let named = Scripted::secured(
        presenting(&ca, "localhost"),
        vec![Step::Answer(200, written(&receipt()))],
    );

    let [by_address, by_name] = [&addressed, &named].map(|server| {
        let at = format!("localhost:{}", server.address().port());
        client_of(&at, ca.pem().as_bytes()).act(&space(), &act())
    });

    let failed = by_address.unwrap_err();
    let untrusted = Class::Transport(Transport::Untrusted {
        cause: Distrust::Certificate,
    });
    assert_eq!(
        (failed.class(), failed.may_have_landed()),
        (&untrusted, false)
    );
    assert_eq!((addressed.taken(), addressed.rest().len()), (1, 0));
    assert_eq!(by_name, Ok(receipt()));
}

/// A plain HTTP server, called over `https`, answers no handshake: the call ends `Untrusted` with
/// the cause `handshake`, after one connection, and is never sent again in plain `http`.
///
/// Scenario: a listener on 127.0.0.1 that, on each connection, reads what the client sent first
/// and answers it as an HTTP server answers bytes it cannot read, 400; it counts its connections.
/// A client trusting an authority of its own reads the task `t1` there over `https`.
///
/// Expected behavior:
/// - the read fails `Untrusted`, `handshake`, and nothing of it may have landed;
/// - the listener took one connection.
#[test]
fn a_plain_server_called_over_https_fails_its_handshake_once() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let taken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&taken);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            counted.fetch_add(1, Ordering::SeqCst);
            let mut hello = [0_u8; 512];
            let _read = stream.read(&mut hello);
            let refused =
                "HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            let _written = stream.write_all(refused.as_bytes());
            let mut rest = Vec::new();
            let _closed = stream.read_to_end(&mut rest);
        }
    });

    let failed =
        (client(address, authority().pem().as_bytes()).read(&space(), &read())).unwrap_err();

    let handshake = Class::Transport(Transport::Untrusted {
        cause: Distrust::Handshake,
    });
    assert_eq!(
        (failed.class(), failed.may_have_landed()),
        (&handshake, false)
    );
    assert_eq!(taken.load(Ordering::SeqCst), 1);
}

/// A bundle that holds no certificate, or one that does not read, is refused when the client is
/// given it, and not at its first call.
///
/// Scenario: a client of `https://munus.example` given a bundle of no PEM at all, and one whose
/// one certificate's body is no base64.
///
/// Expected behavior:
/// - each is refused; the first says the bundle holds no certificate.
#[test]
fn a_bundle_that_holds_no_certificate_or_one_that_does_not_read_is_refused_when_given() {
    let server: Server = "https://munus.example".parse().unwrap();
    let made = || Client::new(server.clone(), TOKEN, &principal()).unwrap();
    let broken = b"-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n";

    let empty = made().trusting(b"no certificate").unwrap_err();
    let unread = made().trusting(broken);

    assert_eq!(
        empty.to_string(),
        "A bundle of certificates is not taken: the bundle holds no certificate."
    );
    assert!(unread.is_err(), "{unread:?}");
}
