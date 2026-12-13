// SPDX-License-Identifier: Apache-2.0
//! The calls refused before any connection: a URL the crate does not call, and an address the
//! policy does not allow, written in the URL or resolved from a name.

use std::collections::BTreeMap;
use std::time::Duration;

use munus_egress::{Caps, Egress, Policy, Unanswered};

use crate::scripted::{Answering, Scripted, Server, run};

/// A second.
const SECOND: Duration = Duration::from_secs(1);

/// A URL that is not `http`, or names a user or a password or no host, is refused before any
/// resolution.
///
/// Scenario: calls to `https://127.0.0.1/door`, `ftp://127.0.0.1/door`, `http://ana@127.0.0.1/door`,
/// which names a user, `http:///door`, `/door` and `not a url`, under a policy that allows the
/// loopback address.
///
/// Expected behavior:
/// - `https` and `ftp` are refused as schemes the crate does not call;
/// - the rest are refused as addresses.
#[test]
fn a_url_the_crate_does_not_call_is_refused() {
    let egress = Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), Caps::STANDARD);
    let urls = [
        "https://127.0.0.1/door",
        "ftp://127.0.0.1/door",
        "http://ana@127.0.0.1/door",
        "http:///door",
        "/door",
        "not a url",
    ];

    let refused = urls.map(|url| run(egress.post(url, &[], String::new(), SECOND)));

    let address = |why: &str| Err(Unanswered::Address(why.to_owned()));
    assert_eq!(
        refused,
        [
            Err(Unanswered::Scheme("https".to_owned())),
            Err(Unanswered::Scheme("ftp".to_owned())),
            address("a user or a password"),
            address("no URL"),
            address("no scheme"),
            address("no URL"),
        ]
    );
}

/// An address that is not public, written in the URL, is refused unless the policy names it, and
/// nothing is connected to.
///
/// Scenario: a server on this machine; calls to it, and to `10.0.0.1`, `172.16.0.1`,
/// `192.168.1.1`, `169.254.169.254`, `[::1]`, `[fd00:ec2::254]` and `[::ffff:127.0.0.1]`, under
/// the empty policy; then to the server and to `169.254.169.254` under a policy that names the
/// loopback address and `169.254.0.0/16`.
///
/// Expected behavior:
/// - under the empty policy each is refused, naming its address, and the server is never
///   connected to;
/// - under the other the server answers, and the metadata service is still refused.
#[test]
fn an_address_that_is_not_public_is_refused_unless_the_policy_names_it() {
    let server = Server::answering(Answering::Whole(200, Vec::new(), b"ok".to_vec()));
    let port = server.at.port();
    let hosts = [
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "169.254.169.254",
        "[::1]",
        "[fd00:ec2::254]",
        "[::ffff:127.0.0.1]",
    ];
    let empty = Egress::new(Policy::default(), Caps::STANDARD);
    let named = Egress::new(
        Policy::read(&["127.0.0.1", "169.254.0.0/16"]).unwrap(),
        Caps::STANDARD,
    );
    let call = |egress: &Egress, host: &str| {
        run(egress.post(
            &format!("http://{host}:{port}/door"),
            &[],
            String::new(),
            SECOND,
        ))
    };

    let refused = hosts.map(|host| call(&empty, host));
    let connections = server.connections();
    let allowed = [
        call(&named, "127.0.0.1").map(|answer| answer.status),
        call(&named, "169.254.169.254").map(|answer| answer.status),
    ];

    let forbidden = |text: &str| Err(Unanswered::Forbidden(text.parse().unwrap()));
    assert_eq!(
        refused,
        [
            forbidden("127.0.0.1"),
            forbidden("10.0.0.1"),
            forbidden("172.16.0.1"),
            forbidden("192.168.1.1"),
            forbidden("169.254.169.254"),
            forbidden("::1"),
            forbidden("fd00:ec2::254"),
            forbidden("::ffff:127.0.0.1"),
        ]
    );
    assert_eq!(connections, 0);
    assert_eq!(
        allowed,
        [
            Ok(200),
            forbidden("169.254.169.254").map(|_: munus_egress::Answer| 0)
        ]
    );
}

/// A name that resolves to an address that is not public is refused unless the policy names it,
/// and a name that resolves to nothing is unresolved.
///
/// Scenario: a resolver that answers `door.invalid` with a server's address on this machine, and
/// `nowhere.invalid` with nothing; calls to `door.invalid` under the empty policy and under one
/// that names the loopback address, and to `nowhere.invalid`.
///
/// Expected behavior:
/// - under the empty policy the call is refused, naming the loopback address, and the server is
///   never connected to;
/// - under the other the server answers;
/// - `nowhere.invalid` is unresolved.
#[test]
fn a_name_that_resolves_to_an_address_that_is_not_public_is_refused_unless_named() {
    let server = Server::answering(Answering::Whole(200, Vec::new(), b"ok".to_vec()));
    let resolver = || Scripted {
        answers: BTreeMap::from([
            ("door.invalid".to_owned(), vec![vec![server.at]]),
            ("nowhere.invalid".to_owned(), vec![Vec::new()]),
        ]),
        ..Scripted::default()
    };
    let url = |host: &str| format!("http://{host}:{}/door", server.at.port());
    let empty = Egress::resolving(Policy::default(), Caps::STANDARD, resolver());
    let named = Egress::resolving(
        Policy::read(&["127.0.0.1"]).unwrap(),
        Caps::STANDARD,
        resolver(),
    );

    let refused = run(empty.post(&url("door.invalid"), &[], String::new(), SECOND));
    let connections = server.connections();
    let answered = run(named.post(&url("door.invalid"), &[], String::new(), SECOND));
    let unresolved = run(named.post(&url("nowhere.invalid"), &[], String::new(), SECOND));

    assert_eq!(refused, Err(Unanswered::Forbidden([127, 0, 0, 1].into())));
    assert_eq!(connections, 0);
    assert_eq!(answered.map(|answer| answer.status), Ok(200));
    assert_eq!(unresolved, Err(Unanswered::Unresolved));
}

/// What a call to a URL is refused for, before any resolution: a URL the crate does not call, or
/// a host written as an address the policy does not allow; and nothing for a name, which only a
/// call can tell.
///
/// Scenario: under a policy that names the loopback address, `https://door.example/bell`,
/// `http://ana@door.example/bell`, `http://10.0.0.1/bell`, `http://[::ffff:0:169.254.169.254]/`,
/// `http://localhost/bell`, `http://127.0.0.1/bell` and `http://93.184.215.14/bell`.
///
/// Expected behavior:
/// - the first two for their scheme and their user, the next two as forbidden addresses;
/// - the name, the allowed address and the public one are refused nothing.
#[test]
fn a_url_is_refused_before_any_resolution_where_it_can_be() {
    let egress = Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), Caps::STANDARD);
    let urls = [
        "https://door.example/bell",
        "http://ana@door.example/bell",
        "http://10.0.0.1/bell",
        "http://[::ffff:0:169.254.169.254]/",
        "http://localhost/bell",
        "http://127.0.0.1/bell",
        "http://93.184.215.14/bell",
    ];

    let refused = urls.map(|url| egress.refuses(url));

    assert_eq!(
        refused,
        [
            Some(Unanswered::Scheme("https".to_owned())),
            Some(Unanswered::Address("a user or a password".to_owned())),
            Some(Unanswered::Forbidden("10.0.0.1".parse().unwrap())),
            Some(Unanswered::Forbidden(
                "::ffff:0:169.254.169.254".parse().unwrap()
            )),
            None,
            None,
            None,
        ]
    );
}
