// SPDX-License-Identifier: Apache-2.0
//! The start of `munus front` and the defence of its calls: a card that points inside is refused
//! at start, a host that resolves elsewhere after start is refused at the call, and an answer over
//! the cap or one that trickles is cut, never held for ever; munus's token never reaches the agent,
//! which is sent its own, read from its file.

use std::io::Write as _;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egress::{Connect, Connecting, Direct, Resolve, Resolving, Unanswered};
use munus_a2a::front::{policy, reached, reached_by};
use munus_a2a::{Away, Credential, Failed, ForGood};
use serde_json::json;

use crate::scripted::{Scripted, run};

/// A resolver the test scripts: each host to the addresses it is set to, at the port asked.
#[derive(Clone, Default)]
struct Scripting(Arc<Mutex<Vec<Set>>>);

/// A host, and the addresses it resolves to.
type Set = (String, Vec<&'static str>);

impl Scripting {
    /// Resolves `host` to `addresses` from now on.
    fn set(&self, host: &str, addresses: Vec<&'static str>) {
        let mut set = self.0.lock().unwrap();
        set.retain(|(named, _)| named != host);
        set.push((host.to_owned(), addresses));
    }
}

impl Resolve for Scripting {
    fn resolve<'a>(&'a self, host: &'a str, port: u16) -> Resolving<'a> {
        let found: Vec<SocketAddr> = (self.0.lock().unwrap().iter())
            .find(|(named, _)| named == host)
            .map_or_default(|(_, addresses)| {
                (addresses.iter())
                    .map(|address| SocketAddr::new(address.parse().unwrap(), port))
                    .collect()
            });
        Box::pin(async move { Ok(found) })
    }
}

/// What opens a call's connection as the test scripts it: it keeps each address it is asked, and
/// opens a connection to one of this machine alone, so that no call can reach another, whatever
/// the code does.
#[derive(Clone, Default)]
struct Counting(Arc<Mutex<Vec<SocketAddr>>>);

impl Counting {
    /// Returns each address it was asked that is not of this machine.
    fn outside(&self) -> Vec<SocketAddr> {
        let asked = self.0.lock().unwrap();
        (asked.iter().copied())
            .filter(|address| !address.ip().is_loopback())
            .collect()
    }
}

impl Connect for Counting {
    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        self.0.lock().unwrap().push(address);
        if address.ip().is_loopback() {
            return Direct.connect(address);
        }
        Box::pin(async { Err(std::io::Error::from(std::io::ErrorKind::ConnectionRefused)) })
    }
}

/// A card whose one interface is JSON-RPC at `url`, asking for a bearer credential.
fn card(url: &str) -> String {
    json!({
        "name": "Translator", "description": "Translates.", "version": "1.0.0",
        "supportedInterfaces": [{ "url": url, "protocolBinding": "JSONRPC", "protocolVersion": "1.0" }],
        "capabilities": {}, "defaultInputModes": [], "defaultOutputModes": [], "skills": [],
        "securitySchemes": { "bearer": { "httpAuthSecurityScheme": { "scheme": "Bearer" } } },
        "securityRequirements": [{ "schemes": { "bearer": { "list": [] } } }]
    })
    .to_string()
}

/// A file of the test's own holding the agent's credential.
fn token(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("front-{name}-{}.token", std::process::id()));
    std::fs::write(&path, "agent-secret\n").unwrap();
    path
}

/// A card that names an interface inside, on another host than the card's, is refused at start
/// naming the address, and taken where `--allow` holds it; a cloud's metadata service never.
///
/// Scenario: a card at `card.test`, resolved to 127.0.0.1, whose interface is at `inside.test`,
/// resolved to 10.0.0.5, then to 169.254.169.254; each started with no `--allow`, then with
/// `--allow 10.0.0.0/8` and `--allow 169.254.0.0/16`.
///
/// Expected behavior:
/// - with no `--allow`, `agent_unfit`, `address`, naming 10.0.0.5;
/// - with `10.0.0.0/8`, the agent is reached;
/// - the metadata address is refused even with `169.254.0.0/16`.
#[test]
fn a_card_that_points_inside_is_refused() {
    let agent = Scripted::answering(vec![(200, card("http://inside.test/rpc"))]);
    let resolver = Scripting::default();
    resolver.set("card.test", vec!["127.0.0.1"]);
    resolver.set("inside.test", vec!["10.0.0.5"]);
    let at = format!("http://card.test:{}/card.json", agent.at.port());
    let file = token("inside");

    let refused = run(reached(&at, &[], Some(file.clone()), resolver.clone()))
        .err()
        .unwrap();
    let allowed = run(reached(
        &at,
        &["10.0.0.0/8".to_owned()],
        Some(file.clone()),
        resolver.clone(),
    ));
    resolver.set("inside.test", vec!["169.254.169.254"]);
    let metadata = run(reached(
        &at,
        &["169.254.0.0/16".to_owned()],
        Some(file),
        resolver,
    ))
    .err()
    .unwrap();

    assert_eq!(refused.details()["why"], "address");
    assert_eq!(refused.details()["named"], "10.0.0.5");
    assert!(allowed.is_ok());
    assert_eq!(metadata.details()["named"], "169.254.169.254");
}

/// A card over plain `http` on a public address is refused at start, naming the address, before
/// anything is sent there: the agent's credential goes in clear to the machine's own loopback
/// alone, or where `--allow` says.
///
/// Scenario: a card at `http://public.test/card.json`, `public.test` resolved to 93.184.216.34;
/// started with no `--allow`.
///
/// Expected behavior:
/// - `agent_unfit`, `address`, naming 93.184.216.34, within two seconds;
/// - no connection off this machine was asked.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "that nothing waited on a public address is a matter of time"
)]
fn a_card_over_plain_http_on_a_public_address_is_refused() {
    let resolver = Scripting::default();
    resolver.set("public.test", vec!["93.184.216.34"]);
    let file = token("plain");

    let connector = Counting::default();

    let began = std::time::Instant::now();
    let refused = run(reached_by(
        "http://public.test/card.json",
        &[],
        Some(file),
        resolver,
        Arc::new(connector.clone()),
    ))
    .err()
    .unwrap();
    let took = began.elapsed();

    assert_eq!(
        (&refused.details()["why"], &refused.details()["named"]),
        (&json!("address"), &json!("93.184.216.34"))
    );
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert_eq!(connector.outside(), []);
}

/// A card that is not reached is refused naming its URL with no user, no password and no query, any
/// of which may hold a credential.
///
/// Scenario: a card at `card.test`, resolved to 127.0.0.1, on a port where nothing listens, its URL
/// holding a password and a query.
///
/// Expected behavior:
/// - `agent_unfit`, `unreached`, naming the URL with `(hidden)` in place of each.
#[test]
fn a_card_not_reached_is_named_without_what_its_url_may_hide() {
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let resolver = Scripting::default();
    resolver.set("card.test", vec!["127.0.0.1"]);
    let at = format!("http://me:planted@card.test:{port}/card.json?key=planted");

    let refused = run(reached(&at, &[], None, resolver)).err().unwrap();

    let named = format!("http://(hidden)@card.test:{port}/card.json?(hidden)");
    assert_eq!(
        (&refused.details()["why"], &refused.details()["named"]),
        (&json!("unreached"), &json!(named))
    );
}

/// What a card's host earned at start is earned for its scheme: an `https` card's addresses may be
/// reached, over `https` alone; an `http` card's loopback ones over either; any other address over
/// `http` only where `--allow` names it.
///
/// Scenario: a card at `https://secure.test`, resolved to 93.184.216.34 and 10.0.0.5; one at
/// `http://local.test`, resolved to 127.0.0.1; and the first again with `--allow 10.0.0.0/8`.
///
/// Expected behavior:
/// - the `https` card's two addresses are allowed, and neither may be called over `http`;
/// - the loopback address of the `http` card may be;
/// - with `--allow`, 10.0.0.5 may be, and 93.184.216.34 still may not.
#[test]
fn what_an_https_card_earned_is_not_good_for_http() {
    let resolver = Scripting::default();
    resolver.set("secure.test", vec!["93.184.216.34", "10.0.0.5"]);
    resolver.set("local.test", vec!["127.0.0.1"]);
    let (public, inside, local) = (
        "93.184.216.34".parse().unwrap(),
        "10.0.0.5".parse().unwrap(),
        "127.0.0.1".parse().unwrap(),
    );

    let secure = run(policy("https://secure.test/card.json", &[], &resolver)).unwrap();
    let plain = run(policy("http://local.test/card.json", &[], &resolver)).unwrap();
    let allowed = run(policy(
        "https://secure.test/card.json",
        &["10.0.0.0/8".to_owned()],
        &resolver,
    ))
    .unwrap();

    assert!(secure.allows(public) && secure.allows(inside));
    assert!(!secure.names(public) && !secure.names(inside));
    assert!(plain.names(local));
    assert!(allowed.names(inside) && !allowed.names(public));
}

/// An interface over plain `http` on a public address is refused at start, though its card is
/// read over `http` from the machine itself, before anything is sent to the interface, and though
/// `--allow` names a range that holds it: a range names the addresses that are not public.
///
/// Scenario: a card at `card.test`, resolved to 127.0.0.1, whose interface is at
/// `http://public.test/rpc`, resolved to 93.184.216.34; started with no `--allow`, then with
/// `--allow 93.184.0.0/16,0.0.0.0/0`.
///
/// Expected behavior:
/// - each `agent_unfit`, `address`, naming 93.184.216.34;
/// - no connection off this machine was asked.
#[test]
fn an_interface_over_plain_http_on_a_public_address_is_refused_at_start() {
    let agent = Scripted::answering(vec![(200, card("http://public.test/rpc")); 2]);
    let resolver = Scripting::default();
    resolver.set("card.test", vec!["127.0.0.1"]);
    resolver.set("public.test", vec!["93.184.216.34"]);
    let at = format!("http://card.test:{}/card.json", agent.at.port());
    let public = ["93.184.0.0/16".to_owned(), "0.0.0.0/0".to_owned()];
    let connector = Counting::default();

    let refused = [&[][..], &public[..]].map(|allow| {
        let token = Some(token("interface-plain"));
        let connecting = Arc::new(connector.clone());
        let started = reached_by(&at, allow, token, resolver.clone(), connecting);
        let refused = run(started).err().unwrap();
        (
            refused.details()["why"].clone(),
            refused.details()["named"].clone(),
        )
    });

    let named = (json!("address"), json!("93.184.216.34"));
    assert_eq!(refused, [named.clone(), named]);
    assert_eq!(connector.outside(), []);
}

/// The interface's host resolving to another address after start is refused at the call, since
/// each call is checked again: the start allowed the addresses it resolved to then, not the host.
///
/// Scenario: a card and its interface at `agent.test`, resolved to 127.0.0.1 at start; then
/// `agent.test` resolves to 10.0.0.9, and the agent is asked for a task.
///
/// Expected behavior:
/// - the call is refused before it leaves, barred from 10.0.0.9.
#[test]
fn a_host_that_resolves_elsewhere_after_start_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let at = format!("http://agent.test:{port}/card.json");
    let body = card(&format!("http://agent.test:{port}/rpc"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut head = [0_u8; 2_048];
            let _read = std::io::Read::read(&mut stream, &mut head);
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            drop(stream.write_all(answer.as_bytes()));
        }
    });
    let resolver = Scripting::default();
    resolver.set("agent.test", vec!["127.0.0.1"]);

    let (agent, _, _) = run(reached(
        &at,
        &[],
        Some(token("elsewhere")),
        resolver.clone(),
    ))
    .unwrap();
    resolver.set("agent.test", vec!["10.0.0.9"]);
    let called = run(agent.task("agent-task-1", None));

    assert_eq!(called, Err(Failed::Barred("10.0.0.9".parse().unwrap())));
}

/// An answer over the cap and one that trickles in are each cut: the call ends, refused for good
/// as too large, or out of reach, and nothing is held for ever.
///
/// Scenario: an agent that answers a task of 70 KiB; and one that writes its head and then one
/// byte every half second, past the call's three seconds.
///
/// Expected behavior:
/// - the first call ends for good, `TooLarge`;
/// - the second ends out of reach, `TimedOut`, at the call's three seconds.
#[test]
fn an_answer_over_the_cap_and_one_that_trickles_are_cut() {
    let large = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"pad\":\"{}\"}}}}",
        "x".repeat(70 * 1_024)
    );
    let big = Scripted::answering(vec![(200, large)]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let slow_at = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut head = [0_u8; 2_048];
            let _read = std::io::Read::read(&mut stream, &mut head);
            drop(stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n"));
            let (_pace, paced) = std::sync::mpsc::channel::<()>();
            for _ in 0..100 {
                if stream.write_all(b" ").is_err() {
                    break;
                }
                let _paused = paced.recv_timeout(Duration::from_millis(500));
            }
        }
    });

    let cut = run(big
        .agent("/rpc", munus_a2a::Binding::JsonRpc, None)
        .task("t", None));
    let trickled = run(Scripted::agent_at(slow_at, "/rpc").task("t", None));

    assert_eq!(cut, Err(Failed::ForGood(ForGood::TooLarge)));
    assert_eq!(
        trickled,
        Err(Failed::Away(Away::Unanswered(Unanswered::TimedOut)))
    );
}

/// The front reads an answer as large as munus takes a call's body, and refuses one byte more for
/// good: what munus could keep is never refused before it.
///
/// Scenario: an agent started as the front starts it, which answers a task of 1,048,576 bytes,
/// then one of a byte more.
///
/// Expected behavior:
/// - the first is read; the second is refused for good, `TooLarge`.
#[test]
fn an_answer_as_large_as_munus_takes_is_read_and_one_larger_refused() {
    let padded = |length: usize| {
        let bare = json!({ "jsonrpc": "2.0", "id": 1, "result": { "id": "t", "contextId": "c", "status": { "state": "TASK_STATE_WORKING" } }, "pad": "" })
            .to_string();
        bare.replace(
            r#""pad":"""#,
            &format!(r#""pad":"{}""#, "x".repeat(length - bare.len())),
        )
    };
    let agent = Scripted::serving(|url| {
        vec![
            (200, card(&url("/rpc"))),
            (200, padded(1_048_576)),
            (200, padded(1_048_577)),
        ]
    });
    let at = agent.url("/card.json");

    let (front, _, _) = run(reached(&at, &[], Some(token("large")), egress::System)).unwrap();
    let (whole, over) = run(async { (front.task("t", None).await, front.task("t", None).await) });

    assert_eq!(whole.map(|task| task.id), Ok("t".to_owned()));
    assert_eq!(over, Err(Failed::ForGood(ForGood::TooLarge)));
}

/// The agent's credential is read from its file at each call: a credential turned in the file
/// is sent at the next call, and a file gone stops the call before it leaves.
///
/// Scenario: an agent that answers tasks; one call, the file rewritten, a second call, the file
/// removed, a third.
///
/// Expected behavior:
/// - the first carries `Bearer agent-secret`, the second `Bearer turned`;
/// - the third ends for a credential unread, and the agent heard two calls but the card.
#[test]
fn the_agent_s_credential_is_read_at_each_call() {
    let task = json!({ "jsonrpc": "2.0", "id": 1, "result": { "id": "t", "contextId": "c", "status": { "state": "TASK_STATE_WORKING" } } });
    let agent = Scripted::serving(|url| vec![(200, card(&url("/rpc"))), (200, task.to_string())]);
    let at = agent.url("/card.json");
    let file = token("turned");

    let (front, _, _) = run(reached(&at, &[], Some(file.clone()), egress::System)).unwrap();
    let first = run(front.task("t", None));
    std::fs::write(&file, "turned\n").unwrap();
    let second = run(front.task("t", None));
    std::fs::remove_file(&file).unwrap();
    let third = run(front.task("t", None));

    let heard = agent.heard();
    assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
    assert_eq!(
        heard[1].header("authorization"),
        Some("Bearer agent-secret")
    );
    assert_eq!(heard[2].header("authorization"), Some("Bearer turned"));
    assert_eq!(third, Err(Failed::Credential(Credential::Unread)));
    assert_eq!(heard.len(), 3);
}
