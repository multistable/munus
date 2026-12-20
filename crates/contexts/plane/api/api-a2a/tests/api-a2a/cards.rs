// SPDX-License-Identifier: Apache-2.0
//! An agent's card: what the runtime said and the address's name for the rest, its tag, and the
//! paths that can be no agent's.

use munus_api_a2a::{Cards, Issuer};
use serde_json::{Value, json};

use crate::edge::{BO, Edge, development, text};
use crate::scripted::Scripted;

/// The path of a card under an agent's URL, or a host's.
const CARD: &str = "/.well-known/agent-card.json";

/// Returns the card at `agent`, as an edge in development answers it to a caller with no credential
/// and no version, whose address `agent/bo` has the card `says`.
fn card(says: Option<&str>, agent: &str) -> Value {
    let machine = match says {
        Some(says) => Scripted::default().carding("agent/bo", says),
        None => Scripted::default(),
    };
    let edge = Edge::start(machine, development());
    let call = edge.call("GET", &format!("{agent}{CARD}"));
    let answer = call.without("authorization").without("a2a-version").send();
    assert_eq!(
        (answer.status(), answer.header("content-type")),
        (200, Some("application/json")),
        "{answer:?}"
    );
    answer.json()
}

/// Returns the extensions a card declares, none required, send's with `params` where it is given
/// them.
pub fn declared(params: Option<Value>) -> Value {
    let base = "https://w3id.org/munus/a2a/";
    let declared = |name: &str, description: &str| json!({ "uri": format!("{base}{name}/v1"), "description": description, "required": false });
    let mut send = declared(
        "send",
        "Preview. A send's deadline and a wake, read from the request's metadata under this URI; what was decided of the wake, at the answer's. Params: whether this agent can be woken.",
    );
    if let Some(params) = params {
        send["params"] = params;
    }
    json!([
        declared(
            "custody",
            "Preview. Where a task stands in munus, how it ended and its deadline, at the task's metadata under this URI, for a call that names it in A2A-Extensions."
        ),
        send
    ])
}

/// A card says what its runtime said and, for each thing it left out, what the address gives; and
/// every field A2A requires is there.
///
/// Scenario: the card of `agent/bo`, whose runtime said everything a card may; one whose runtime
/// said a name alone and that it may be woken; and the card of an address with none (A2A 1.0,
/// §4.4, §8.2).
///
/// Expected behavior:
/// - the first is asserted whole: each of munus's words in A2A's, a skill that gives neither a name
///   nor a tag named by its id, and both bindings at the agent's own URL, JSON-RPC first;
/// - the second is the third but for its name.
#[test]
fn a_card_says_what_the_runtime_said_and_the_address_for_the_rest() {
    let says = r#"{"name":"Sums","summary":"Answers sums.","version":"2.1","wait":"60","repeat_safe":true,
        "skills":[{"id":"sums","summary":"Adds."},{"id":"proofs","summary":"Checks.","name":"Proofs","tags":["logic"],"examples":["p?"]}],
        "accepts":["text/markdown"],"gives":["text/plain","image/png"]}"#;

    let whole = card(Some(says), BO);
    let mut named = card(Some(r#"{"name":"Sums","wakeable":true}"#), BO);
    let none = card(None, BO);

    let url = "https://here.example/a2a/dev/agent/bo";
    let stands = json!({
        "supportedInterfaces": [
            { "url": url, "protocolBinding": "JSONRPC", "protocolVersion": "1.0" },
            { "url": url, "protocolBinding": "HTTP+JSON", "protocolVersion": "1.0" }
        ],
        "capabilities": {
            "streaming": true, "pushNotifications": false, "extendedAgentCard": false,
            "extensions": declared(None)
        },
        "securitySchemes": { "bearer": { "httpAuthSecurityScheme": { "scheme": "Bearer" } } },
        "securityRequirements": [{ "schemes": { "bearer": {} } }]
    });
    let due = |says: Value| {
        let mut due = stands.clone();
        due.as_object_mut()
            .unwrap()
            .extend(says.as_object().unwrap().clone());
        due
    };
    assert_eq!(
        whole,
        due(json!({
            "name": "Sums", "description": "Answers sums.", "version": "2.1",
            "defaultInputModes": ["text/markdown"], "defaultOutputModes": ["text/plain", "image/png"],
            "skills": [
                { "id": "sums", "name": "sums", "description": "Adds.", "tags": ["sums"] },
                { "id": "proofs", "name": "Proofs", "description": "Checks.", "tags": ["logic"], "examples": ["p?"] }
            ]
        }))
    );
    assert_eq!(
        none,
        due(json!({
            "name": "agent/bo",
            "description": "The address agent/bo, which takes messages and answers them.",
            "version": "unstated",
            "defaultInputModes": ["text/plain", "application/json"], "defaultOutputModes": ["text/plain"],
            "skills": [{
                "id": "message", "name": "Message", "description": "Takes a message and answers it.",
                "tags": ["message"]
            }]
        }))
    );
    assert_eq!(named["name"], "Sums");
    named["name"] = none["name"].clone();
    assert_eq!(named, none);
}

/// Send's declaration says how its agent is woken, as its `params`, only where a card is read by
/// those the seam lets in, as munus's own read of a card is; a card anyone may read says nothing of
/// it.
///
/// Scenario: bo's runtime says it may be woken, and then also that each arrival wakes it; each
/// card read where cards are for those let in, with the token, and the second where they are
/// anyone's.
///
/// Expected behavior:
/// - let in: send's `params` are `wakeable` true and `arrivalsWake` false, then both true, and
///   custody has none;
/// - anyone's: send is declared with no `params`.
#[test]
fn send_s_params_say_how_its_agent_is_woken_where_cards_are_let_in() {
    let declarations = |cards: Cards, says: &str| {
        let facing = munus_api_a2a::Facing {
            cards,
            ..development()
        };
        let edge = Edge::start(Scripted::default().carding("agent/bo", says), facing);
        let answer = edge.call("GET", &format!("{BO}{CARD}")).send();
        assert_eq!(answer.status(), 200, "{answer:?}");
        answer.json()["capabilities"]["extensions"].clone()
    };
    let wakeable = r#"{"wakeable":true}"#;
    let arrivals = r#"{"wakeable":true,"arrivals_wake":true}"#;

    let woken = declarations(Cards::LetIn, wakeable);
    let each_arrival = declarations(Cards::LetIn, arrivals);
    let anyone = declarations(Cards::Anyone, arrivals);

    assert_eq!(
        woken,
        declared(Some(json!({ "wakeable": true, "arrivalsWake": false })))
    );
    assert_eq!(
        each_arrival,
        declared(Some(json!({ "wakeable": true, "arrivalsWake": true })))
    );
    assert_eq!(anyone, declared(None));
}

/// An address nobody described has the card of one that can have nobody: nothing in it says which.
///
/// Scenario: the cards of `agent/bo`, whose runtime gave none, of `agent/zed`, which nobody holds,
/// and of `desk/7`, of a role nobody declared, the machine answering none for each; each card with
/// its own address written `agent/bo`.
///
/// Expected behavior:
/// - the three are one card.
#[test]
fn an_address_nobody_described_has_the_card_of_one_nobody_holds() {
    let edge = Edge::start(Scripted::default(), development());
    let cards = ["agent/bo", "agent/zed", "desk/7"].map(|seat| {
        let answer = edge.call("GET", &format!("/a2a/dev/{seat}{CARD}")).send();
        (answer.status(), answer.body().replace(seat, "agent/bo"))
    });

    assert_eq!(cards[0].0, 200);
    assert_eq!(cards[0], cards[1]);
    assert_eq!(cards[0], cards[2]);
}

/// A path that can be no agent's is answered 404, and asks the machine nothing; one that can is
/// answered, whatever it names.
///
/// Scenario: the cards at paths with an empty role, an empty key, an escape cut short, a role that
/// holds an escaped `/`, of another space, of a path one segment too long, at the root where no
/// address is named for it, and outside `/a2a`; then at one whose key holds an escaped `/`.
///
/// Expected behavior:
/// - each of the first is answered 404, in the form of A2A's HTTP+JSON;
/// - the machine is asked the last alone, of the address `review/cases/c 7`.
#[test]
fn a_path_that_can_be_no_agent_s_is_404() {
    let edge = Edge::start(Scripted::default(), development());

    let refused = [
        "/a2a/dev//bo",
        "/a2a/dev/agent/",
        "/a2a/dev/agent/b%2",
        "/a2a/dev/a%2Fb/c",
        "/a2a/elsewhere/agent/bo",
        "/a2a/dev/agent/bo/more",
        "",
        "/agent/bo",
    ]
    .map(|path| edge.call("GET", &format!("{path}{CARD}")).send());
    let taken = edge
        .call("GET", &format!("/a2a/dev/review/cases%2Fc%207{CARD}"))
        .send();

    for answer in &refused {
        assert_eq!(answer.status(), 404, "{answer:?}");
        assert_eq!(answer.json()["error"]["code"], 404, "{answer:?}");
    }
    assert_eq!(taken.json()["name"], "review/cases/c 7");
    let asked = [(String::new(), "review/cases/c 7".to_owned())];
    assert_eq!(edge.machine.asked(), asked);
}

/// A card's tag is its bytes', so that a caller who has the card is told so, and one who has
/// another is given it.
///
/// Scenario: two reads of one card; then reads whose `If-None-Match` is its tag, the tag weakened,
/// the tag among others, `*`, and another tag; and the card of another address (A2A 1.0, §8.6).
///
/// Expected behavior:
/// - the two are the same bytes under one tag, to be kept a minute;
/// - each of the next four is answered 304 with the tag and no body, and the other tag 200;
/// - the other address's card has another tag.
#[test]
fn a_card_s_tag_is_its_bytes() {
    let edge = Edge::start(Scripted::default(), development());
    let read = edge.call("GET", &format!("{BO}{CARD}"));

    let first = read.send();
    let tag = first.header("etag").unwrap().to_owned();
    let held = [
        tag.clone(),
        format!("W/{tag}"),
        format!("\"other\", {tag}"),
        "*".to_owned(),
    ]
    .map(|tags| read.clone().with("if-none-match", &tags).send());
    let other = read.clone().with("if-none-match", "\"other\"").send();
    let zed = edge
        .call("GET", &format!("/a2a/dev/agent/zed{CARD}"))
        .send();

    assert_eq!(first.header("cache-control"), Some("max-age=60"));
    assert_eq!(first, read.send());
    for answer in &held {
        assert_eq!(
            (answer.status(), answer.header("etag"), answer.body()),
            (304, Some(tag.as_str()), "")
        );
    }
    assert_eq!(other.status(), 200);
    assert_ne!(zed.header("etag"), Some(tag.as_str()));
}

/// Where cards are for whoever is let in, a card asks for a credential, and names the issuers of
/// the tokens it takes; the host's root gives the card of the address it names.
///
/// Scenario: an edge whose cards are for callers let in, whose tokens two issuers sign, and whose
/// root is `agent/bo`; the card read with no credential, with the token, and at the root.
///
/// Expected behavior:
/// - the first is answered 401 with `www-authenticate: Bearer`, and asks the machine nothing;
/// - the second names both issuers, each with its audience;
/// - the root's is the same card, whose interfaces are at the agent's own URL.
#[test]
fn cards_need_a_credential_unless_they_are_for_anyone() {
    let issuer = |issuer: &str, audience: &str| Issuer {
        issuer: issuer.to_owned(),
        audience: audience.to_owned(),
    };
    let facing = munus_api_a2a::Facing {
        cards: Cards::LetIn,
        root: Some(text("agent/bo")),
        issuers: vec![
            issuer("platform", "munus"),
            issuer("https://iss.example", "a2a"),
        ],
        ..development()
    };
    let edge = Edge::start(Scripted::default(), facing);
    let read = edge.call("GET", &format!("{BO}{CARD}"));

    let without = read.clone().without("authorization").send();
    let asked = edge.machine.asked();
    let with = read.send();
    let root = edge.call("GET", CARD).send();

    assert_eq!(
        (without.status(), without.header("www-authenticate")),
        (401, Some("Bearer"))
    );
    assert_eq!(asked, []);
    assert_eq!(
        with.json()["securitySchemes"]["bearer"]["httpAuthSecurityScheme"],
        json!({
            "scheme": "Bearer", "bearerFormat": "JWT",
            "description": "A token issued by `platform` for the audience `munus`, or by `https://iss.example` for the audience `a2a`."
        })
    );
    assert_eq!(root.json(), with.json());
}
