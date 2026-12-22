// SPDX-License-Identifier: Apache-2.0
//! The literal retry as a value that outlives the process: written as a text that holds no token
//! and the act whole, read back, sent by a later client of the same server, by its URL, and
//! principal, and withheld from any other; its debug form shows nothing of the act; and the retry
//! kept before an act is sent, the one its failure hands back.

use munus_client::{Class, Client, Failure, Retry, Server, Uncallable, Withheld};
use serde::Deserialize;
use serde_json::json;
use wire::{Act, Text};

use crate::given::{TOKEN, act, client, once, principal, receipt, said, sent, space, written};
use crate::scripted::{Scripted, Step};

/// The spellings of a server's URL that every client reads alike, and the one form each is written in, as the wire's fixtures hold them.
const SERVERS: &str = include_str!("../../../../wire/fixtures/retry/servers.json");

/// The table of `SERVERS`: each URL read and the one form it is written in, and each refused.
#[derive(Deserialize)]
struct Servers {
    read: Vec<Spelled>,
    refused: Vec<String>,
}

/// A URL, and the one form it is written in.
#[derive(Deserialize)]
struct Spelled {
    url: String,
    written: String,
}

/// The failure of `act()`, sent once to `server`, whose script drops its first connection.
fn dropped(server: &Scripted) -> Failure {
    once(server.address()).act(&space(), &act()).unwrap_err()
}

/// A retry written as a text is read back and sent by a later client, byte for byte.
///
/// Scenario: a scripted server that closes the first connection without answering and answers the
/// second with the act's receipt. The act `a1` is sent once, and its retry is written as a text;
/// then a client made anew, of the same server and principal and another token, sends the retry
/// that the text is read back as.
///
/// Expected behavior:
/// - the text is one JSON object of the server's URL, `http://` and its address, the principal
///   `ana`, the space `dev`, the id `a1` and the act as it was sent, in that order, and of nothing
///   else;
/// - the retry read back is the one that was written;
/// - the later client is answered with the receipt;
/// - the server heard the same line and the same bytes twice.
#[test]
fn a_retry_written_as_a_text_is_read_back_and_sent_by_a_later_client_byte_for_byte() {
    let server = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let failure = dropped(&server);

    let text = written(failure.retry().unwrap());
    let read: Retry = serde_json::from_str(&text).unwrap();
    let later = Client::new(server.address(), "dev_another", &principal()).unwrap();
    let answered = later.again(&read);

    let (first, second) = (server.heard(), server.heard());
    assert_eq!(
        text,
        format!(
            r#"{{"server":"http://{}","principal":"ana","space":"dev","id":"a1","body":{}}}"#,
            server.address(),
            written(&written(&act()))
        )
    );
    assert_eq!(Some(&read), failure.retry());
    assert_eq!(answered, Ok(receipt()));
    assert_eq!((&second.line, &second.body), (&first.line, &first.body));
}

/// Neither a retry nor the failure that hands it back shows the client's token.
///
/// Scenario: an act left unsure by a server that closed the connection; its retry written as a
/// text, and the failure with its retry as a log would show them.
///
/// Expected behavior:
/// - neither holds the token.
#[test]
fn neither_a_retry_nor_its_failure_shows_the_token() {
    let server = Scripted::start(vec![Step::Drop]);
    let failure = dropped(&server);

    let text = written(failure.retry().unwrap());
    let logged = format!("{failure:?} {failure}");

    assert!(!text.contains(TOKEN), "{text}");
    assert!(!logged.contains(TOKEN), "{logged}");
}

/// A retry is withheld from a client of another server or another principal, and is as unsure as it was.
///
/// Scenario: the retry of an act made by `ana`, dropped by a scripted server that would answer a
/// second request with the act's receipt; then it is sent by a client of another server as `ana`,
/// and by a client of the same server as `bo`, under whom the id `a1` would name another act (§9,
/// clause 3).
///
/// Expected behavior:
/// - the first is withheld for its server, and the second for its principal;
/// - each hands back the same retry;
/// - neither server heard a request, but for the first's own drop.
#[test]
fn a_retry_is_withheld_from_a_client_of_another_server_or_another_principal() {
    let first = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let second = Scripted::start(vec![Step::Answer(200, written(&receipt()))]);
    let failure = dropped(&first);
    let retry = failure.retry().unwrap();
    let bo = Client::new(first.address(), TOKEN, &Text::new("bo").unwrap()).unwrap();

    let elsewhere = client(second.address()).again(retry).unwrap_err();
    let another = bo.again(retry).unwrap_err();

    assert_eq!(
        (elsewhere.class(), elsewhere.retry()),
        (&Class::Withheld(Withheld::AnotherServer), Some(retry))
    );
    assert_eq!(
        (another.class(), another.retry()),
        (&Class::Withheld(Withheld::AnotherPrincipal), Some(retry))
    );
    assert_eq!((first.rest().len(), second.rest().len()), (1, 0));
}

/// A text that does not hold one act and its server is no retry; one without a principal is the
/// retry of a client that stated none.
///
/// Scenario: the text of a retry of the act `a1`, changed once in each way: without its server;
/// with a server that is an address and no URL; with a body that is not an act; and with the id
/// `a2` beside the act `a1`. Then the text without its principal.
///
/// Expected behavior:
/// - each change is refused, saying what is missing, that the server is no URL the client calls,
///   what the wire says of the body, or that the two ids differ;
/// - the text without its principal is a retry that names none.
#[test]
fn a_text_that_does_not_hold_one_act_and_its_server_is_no_retry() {
    let body = written(&act());
    let whole = json!({"server": "http://127.0.0.1:7117", "principal": "ana", "space": "dev", "id": "a1", "body": body});
    let without = |field: &str| {
        let mut text = whole.clone();
        text.as_object_mut().unwrap().remove(field);
        text
    };
    let with = |field: &str, value: &str| {
        let mut text = whole.clone();
        text[field] = value.into();
        text
    };
    let not_an_act = serde_json::from_str::<Act>("{}").unwrap_err();
    let cases = [
        (without("server"), "missing field `server`".to_owned()),
        (with("server", "127.0.0.1:7117"), Uncallable.to_string()),
        (
            with("body", "{}"),
            format!("the retry's `body` is not an act: {not_an_act}"),
        ),
        (
            with("id", "a2"),
            "the retry's `body` is the act `a1`, and its `id` is `a2`".to_owned(),
        ),
    ];

    assert!(serde_json::from_value::<Retry>(whole.clone()).is_ok());
    let unstated = serde_json::from_value::<Retry>(without("principal")).unwrap();
    assert_eq!(unstated.principal(), None);
    for (text, said) in cases {
        let refused = serde_json::from_value::<Retry>(text).unwrap_err();
        assert_eq!(refused.to_string(), said);
    }
}

/// An act that no server could read is withheld, and hands back no retry.
///
/// Scenario: an act `a1` that states the whole number 9007199254740993, past the largest the wire
/// reads, so that it has no digest to know its receipt by; a scripted server that would answer with
/// the receipt of `a1`.
///
/// Expected behavior:
/// - the act is withheld as one that no server could read, saying what the wire says of the
///   number;
/// - it hands back no retry: nothing was sent, and sent again it would be withheld again;
/// - the server heard nothing.
#[test]
fn an_act_that_no_server_could_read_is_withheld_and_hands_back_no_retry() {
    let server = Scripted::start(vec![Step::Answer(200, written(&receipt()))]);
    let mut past = act();
    past.declared = vec![json!(9_007_199_254_740_993_u64)];
    let said = serde_json::from_str::<Act>(&written(&past))
        .unwrap_err()
        .to_string();

    let failure = client(server.address()).act(&space(), &past).unwrap_err();

    assert_eq!(
        (failure.class(), failure.retry()),
        (&Class::Withheld(Withheld::Unreadable { said }), None)
    );
    assert_eq!(server.rest(), []);
}

/// A retry written holds the act's content whole, and neither its debug form nor its failure's
/// shows anything of the act but what names it.
///
/// Scenario: a scripted server that closes the connection without answering; the client sends
/// `s1`, which states its seat and deadline and carries a content, once, and is left unsure.
///
/// Expected behavior:
/// - the retry written as a text holds the content's text;
/// - neither the retry's debug form nor the failure's holds the content's text or the deadline
///   the act states;
/// - each names the act by its server's URL, its principal, its space, its id and its digest.
#[test]
fn a_retry_written_holds_the_content_and_its_debug_form_shows_none_of_the_act() {
    let server = Scripted::start(vec![Step::Drop]);
    let act = sent(said());
    let failure = once(server.address()).act(&space(), &act).unwrap_err();
    let retry = failure.retry().unwrap();

    let text = written(retry);
    let shown = [format!("{retry:?}"), format!("{failure:?}")];

    assert!(text.contains("A quote for the fleet"), "{text}");
    let names = [
        format!("http://{}", server.address()),
        "\"ana\"".to_owned(),
        "\"dev\"".to_owned(),
        "\"s1\"".to_owned(),
        act.digest().unwrap().as_str().to_owned(),
    ];
    for shown in shown {
        assert!(!shown.contains("A quote for the fleet"), "{shown}");
        assert!(!shown.contains("1209600"), "{shown}");
        for name in &names {
            assert!(shown.contains(name.as_str()), "{name} in {shown}");
        }
    }
}

/// A server is the one its URL names, so a retry is withheld from a client that names its server
/// otherwise, though both reach one address.
///
/// Scenario: a scripted server on `127.0.0.1` that closes the first connection without answering
/// and answers the next with the act's receipt. The act `a1` is sent once by a client of
/// `http://127.0.0.1:<port>`; its retry is sent by a client of `http://localhost:<port>`, and then
/// by one of `HTTP://127.0.0.1:<port>/`.
///
/// Expected behavior:
/// - the client of `localhost` withholds the retry, as of another server, and hands it back;
/// - the client of the same URL written otherwise sends it, and is answered with the receipt.
#[test]
fn a_retry_is_withheld_from_a_client_that_names_its_server_otherwise() {
    let server = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let port = server.address().port();
    let named = |url: String| {
        let server: Server = url.parse().unwrap();
        Client::new(server, TOKEN, &principal()).unwrap()
    };
    let failure = dropped(&server);
    let retry = failure.retry().unwrap();

    let by_name = named(format!("http://localhost:{port}")).again(retry);
    let written_otherwise = named(format!("HTTP://127.0.0.1:{port}/")).again(retry);

    let withheld = by_name.unwrap_err();
    assert_eq!(
        (withheld.class(), withheld.retry()),
        (&Class::Withheld(Withheld::AnotherServer), Some(retry))
    );
    assert_eq!(written_otherwise, Ok(receipt()));
}

/// A retry kept before an act is sent is the one the act's failure hands back, for a send, a take
/// and a release.
///
/// Scenario: for each of three acts as the wire carries them, a send to `agent/ana` with its
/// content, a take of `task-1` and a release of `hold-1`, each made as `agent/bo`: its retry kept
/// with `Retry::of`, of the server's address, the principal `ana` and the space `dev`; then the act
/// sent once by a client of that server, whose script closes the connection without answering.
///
/// Expected behavior:
/// - each act fails, unsure, and hands back a retry equal to the one kept before it was sent;
/// - each kept retry is written as the same text as the one handed back.
#[test]
fn a_retry_kept_before_an_act_is_sent_is_the_one_its_failure_hands_back() {
    let acts = [
        r#"{"id":"s1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"],"content":"status?"}"#,
        r#"{"id":"t2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#,
        r#"{"id":"l1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#,
    ];

    for line in acts {
        let act: Act = serde_json::from_str(line).unwrap();
        let server = Scripted::start(vec![Step::Drop]);
        let kept = Retry::of(
            &Server::from(server.address()),
            Some(&principal()),
            &space(),
            &act,
        )
        .unwrap();

        let failure = once(server.address()).act(&space(), &act).unwrap_err();

        assert_eq!(failure.retry(), Some(&kept), "{line}");
        assert_eq!(written(failure.retry().unwrap()), written(&kept), "{line}");
    }
}

/// A retry kept for a server written `http` is withheld from a client of the same host and port
/// written `https`: the scheme is part of the server's name, so the act sent again there would be
/// another act, over another channel.
///
/// Scenario: the retry of an act dropped by a scripted server at `http://127.0.0.1:<port>`; then
/// it is sent by a client of `https://127.0.0.1:<port>`, the same host and port.
///
/// Expected behavior:
/// - it is withheld for its server, and hands back the same retry;
/// - the scripted server heard no request but the first's own drop.
#[test]
fn a_retry_kept_for_http_is_withheld_from_https_at_the_same_host_and_port() {
    let first = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let failure = dropped(&first);
    let retry = failure.retry().unwrap();
    let secured: Server = format!("https://{}", first.address()).parse().unwrap();
    let ana = Client::new(secured, TOKEN, &principal()).unwrap();

    let elsewhere = ana.again(retry).unwrap_err();

    assert_eq!(
        (elsewhere.class(), elsewhere.retry()),
        (&Class::Withheld(Withheld::AnotherServer), Some(retry))
    );
    assert_eq!(first.rest().len(), 1);
}

/// A URL is read as the server it names, in one written form, and a URL the client cannot call
/// is refused, by the table every client shares, as a server and as a retry's `server`.
///
/// Scenario: the wire's table of servers (`fixtures/retry/servers.json`): URLs of `http` and of
/// `https`, of a name, a name in its `xn--` form, a name with a last dot and addresses of both
/// kinds, with and without a port and a last `/`, in upper case and lower, the ports 1 and 65535
/// among them; and URLs of either scheme that name a port past 65535, of letters, of letters after
/// digits, 0, with a sign or empty, another scheme, no scheme, a user, a path, a query, a fragment,
/// no host, an address of IPv6 that is not one or that names a zone, a name outside ASCII, a name
/// with `%`, or a host a reader of URLs would take for an IPv4 address written otherwise than as
/// four decimal numbers: short, octal, hexadecimal, one number or with a last dot. Each is read as
/// a server, and as the `server` of the wire's first valid retry. Beside them, an IPv4 address
/// written in IPv6, which the table leaves out, since a URL's reader in another language writes
/// it otherwise.
///
/// Expected behavior:
/// - each of the first is the server written with its scheme in lower case, the host in lower
///   case or as the standard library writes its address, and the port: 443 for `https` and 80
///   for `http` where none is named; the IPv4 address in IPv6 is written in its dotted form; a
///   retry read with it names its server so, and is written with that `server`;
/// - each of the second is refused as a URL the client does not call, as a server and as a
///   retry's `server`, and none is read as either scheme's port.
#[test]
fn a_url_is_read_as_the_server_it_names_in_one_form_by_the_table_every_client_shares() {
    let table: Servers = serde_json::from_str(SERVERS).unwrap();
    let own = Spelled {
        url: "http://[::FFFF:127.0.0.1]:7117".to_owned(),
        written: "http://[::ffff:127.0.0.1]:7117".to_owned(),
    };
    let valid = include_str!("../../../../wire/fixtures/retry/valid.ndjson");
    let first: serde_json::Value = serde_json::from_str(valid.split('\n').next().unwrap()).unwrap();
    let kept = |url: &str| {
        let mut line = first.clone();
        line["server"] = url.into();
        serde_json::from_value::<Retry>(line)
    };

    for Spelled { url, written } in table.read.iter().chain([&own]) {
        let retry = kept(url).unwrap();
        assert_eq!(
            url.parse::<Server>().map(|server| server.to_string()),
            Ok(written.clone()),
            "{url}"
        );
        assert_eq!(
            (
                retry.server().to_string(),
                serde_json::to_value(&retry).unwrap()["server"].clone()
            ),
            (written.clone(), written.as_str().into()),
            "{url}"
        );
    }
    for url in &table.refused {
        assert_eq!(url.parse::<Server>(), Err(Uncallable), "{url}");
        assert!(kept(url).is_err(), "{url}");
    }
    assert_eq!((table.read.len(), table.refused.len()), (16, 43));
}

/// A retry is written in the wire's one shape and read from each shape a client kept.
///
/// Scenario: the wire's retries (`fixtures/retry/`): each valid line; each newer one, among them
/// one the Python client of an earlier release wrote, with a `digest` and its spaces, and one the
/// TypeScript client wrote, with `principal` `null`; and each invalid one.
///
/// Expected behavior:
/// - each valid line is read as a retry and written back byte for byte;
/// - each newer one is read and written back as its line written back, its digest the one its
///   body gives;
/// - each invalid one is refused.
#[test]
fn a_retry_is_written_in_the_wire_s_one_shape_and_read_from_each_shape_kept() {
    #[derive(Deserialize)]
    struct Newer {
        example: String,
        written_back: String,
    }
    #[derive(Deserialize)]
    struct Invalid {
        example: String,
    }
    let valid = include_str!("../../../../wire/fixtures/retry/valid.ndjson");
    let newer: Vec<Newer> =
        serde_json::from_str(include_str!("../../../../wire/fixtures/retry/newer.json")).unwrap();
    let invalid: Vec<Invalid> =
        serde_json::from_str(include_str!("../../../../wire/fixtures/retry/invalid.json")).unwrap();

    for line in valid.lines() {
        let retry: Retry = serde_json::from_str(line).unwrap();
        assert_eq!(written(&retry), line);
    }
    for Newer {
        example,
        written_back,
    } in &newer
    {
        let retry: Retry = serde_json::from_str(example).unwrap();
        assert_eq!(&written(&retry), written_back);
        assert_eq!(serde_json::from_str::<Retry>(written_back).unwrap(), retry);
    }
    for Invalid { example } in &invalid {
        assert!(serde_json::from_str::<Retry>(example).is_err(), "{example}");
    }
    assert_eq!(
        (valid.lines().count(), newer.len(), invalid.len()),
        (4, 3, 13)
    );
}
