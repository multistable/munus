// SPDX-License-Identifier: Apache-2.0
//! A card: read whole by a `GET` of its URL; the interface chosen, the first in a binding the client
//! speaks at `1.0`, with its tenant; and the headers the agent's credential goes in, as the first
//! of its security requirements that can be met whole names them.

use std::path::Path;

use munus_a2a::a2a::AgentCard;
use munus_a2a::{Bearer, Binding, Failed, ForGood, Header, Interface, Named, Unfit, card};
use serde_json::json;

use crate::scripted::{Scripted, run};

/// A card whose interfaces are `interfaces`, each a URL, a binding and a version, and whose
/// security is `security`, its schemes and its requirements.
fn card(interfaces: &[(&str, &str, &str)], security: &serde_json::Value) -> AgentCard {
    let interfaces: Vec<serde_json::Value> = (interfaces.iter())
        .map(|(url, binding, version)| {
            json!({ "url": url, "protocolBinding": binding, "protocolVersion": version })
        })
        .collect();
    let mut card = json!({
        "name": "translator", "description": "translates", "version": "1",
        "supportedInterfaces": interfaces, "capabilities": {},
        "defaultInputModes": ["text/plain"], "defaultOutputModes": ["text/plain"], "skills": []
    });
    if let (Some(card), Some(security)) = (card.as_object_mut(), security.as_object()) {
        card.extend(security.clone());
    }
    serde_json::from_value(card).unwrap()
}

/// The card at an agent's URL is read by a `GET` of it, asking for JSON, and read as a card; one
/// that answers another status is refused with it.
///
/// Scenario: an agent that answers its card's URL with a card, then 404.
///
/// Expected behavior:
/// - the first read is the card, named `translator`, made by `GET /.well-known/agent-card.json`
///   with `accept: application/json`;
/// - the second is refused for good, HTTP 404.
#[test]
fn a_card_is_read_by_a_get_of_its_url() {
    let body = serde_json::to_string(&card(
        &[("http://127.0.0.1:1/a2a", "JSONRPC", "1.0")],
        &json!({}),
    ))
    .unwrap();
    let agent = Scripted::answering(vec![(200, body), (404, "{}".to_owned())]);
    let egress = egress::Egress::new(
        egress::Policy::read(&["127.0.0.1"]).unwrap(),
        egress::Caps::STANDARD,
    );
    let url = agent.url("/.well-known/agent-card.json");

    let (read, missing) = run(async {
        let within = std::time::Duration::from_secs(3);
        (
            card::read(&egress, &url, within).await,
            card::read(&egress, &url, within).await,
        )
    });

    assert_eq!(read.map(|card| card.name), Ok("translator".to_owned()));
    let heard = agent.heard();
    assert_eq!(heard[0].line, "GET /.well-known/agent-card.json HTTP/1.1");
    assert_eq!(heard[0].header("accept"), Some("application/json"));
    assert_eq!(
        missing.map(|card| card.name),
        Err(Failed::ForGood(ForGood::Refused {
            named: Named::Status(404),
            said: None
        }))
    );
}

/// The interface called is the card's first in a binding the client speaks at `1.0`, with the
/// tenant it names; a card with none is unfit, naming what it offers.
///
/// Scenario: a card whose interfaces are gRPC at 1.0, JSON-RPC at 0.3, HTTP+JSON at 1.0 and
/// JSON-RPC at 1.0; the same with the tenant `acme` at its HTTP+JSON one; and one whose only
/// interface is gRPC at 1.0.
///
/// Expected behavior:
/// - the first's is HTTP+JSON at its URL, of no tenant; the second's the same, of `acme`;
/// - the third is unfit, offering `GRPC 1.0`.
#[test]
fn the_first_interface_in_a_binding_it_speaks_at_1_0_is_chosen() {
    let many = card(
        &[
            ("http://agents.example/grpc", "GRPC", "1.0"),
            ("http://agents.example/old", "JSONRPC", "0.3"),
            ("http://agents.example/rest", "HTTP+JSON", "1.0"),
            ("http://agents.example/rpc", "JSONRPC", "1.0"),
        ],
        &json!({}),
    );
    let grpc = card(&[("http://agents.example/grpc", "GRPC", "1.0")], &json!({}));

    let mut tenanted = many.clone();
    tenanted.supported_interfaces[2].tenant = Some("acme".to_owned());

    let chosen = card::interface(&many);
    let of_acme = card::interface(&tenanted);
    let none = card::interface(&grpc);

    let rest = |tenant: Option<&str>| Interface {
        url: "http://agents.example/rest".to_owned(),
        binding: Binding::Rest,
        tenant: tenant.map(str::to_owned),
    };
    assert_eq!(chosen, Ok(rest(None)));
    assert_eq!(of_acme, Ok(rest(Some("acme"))));
    assert_eq!(none, Err(Unfit::NoInterface(vec!["GRPC 1.0".to_owned()])));
}

/// A card asking for `required`, each requirement the names of its schemes, of these: `bearer`,
/// HTTP's; `key`, an API key in the header `X-Agent-Key`; `query`, one in the query; and `oauth`.
fn requiring(required: &[&[&str]]) -> AgentCard {
    let requirements: Vec<serde_json::Value> = (required.iter())
        .map(|names| {
            let schemes: serde_json::Map<String, serde_json::Value> = (names.iter())
                .map(|name| ((*name).to_owned(), json!({ "list": [] })))
                .collect();
            json!({ "schemes": schemes })
        })
        .collect();
    card(
        &[("http://agents.example/rpc", "JSONRPC", "1.0")],
        &json!({
            "securitySchemes": {
                "bearer": { "httpAuthSecurityScheme": { "scheme": "Bearer" } },
                "key": { "apiKeySecurityScheme": { "location": "header", "name": "X-Agent-Key" } },
                "query": { "apiKeySecurityScheme": { "location": "query", "name": "key" } },
                "oauth": { "oauth2SecurityScheme": { "flows": { "clientCredentials": { "tokenUrl": "https://auth.example/token", "scopes": {} } } } }
            },
            "securityRequirements": requirements
        }),
    )
}

/// HTTP's bearer, in `authorization`.
fn bearer() -> Header {
    Header {
        name: "authorization".to_owned(),
        bearer: Bearer::Said,
    }
}

/// The API key's header, in lower case.
fn key() -> Header {
    Header {
        name: "x-agent-key".to_owned(),
        bearer: Bearer::Bare,
    }
}

/// The credential goes in the headers of the first requirement that can be met whole, every
/// scheme it names among them; a requirement that cannot be met is passed over for one that can.
///
/// Scenario: a credential given to cards that ask for: a bearer; an API key; both at once; `oauth`,
/// or else a bearer; a bearer with `oauth`, or else an API key; and nothing.
///
/// Expected behavior:
/// - the bearer's header; the key's; both; the bearer's; the key's; none.
#[test]
fn the_credential_goes_in_the_headers_of_the_first_requirement_met_whole() {
    let cards = [
        requiring(&[&["bearer"]]),
        requiring(&[&["key"]]),
        requiring(&[&["bearer", "key"]]),
        requiring(&[&["oauth"], &["bearer"]]),
        requiring(&[&["bearer", "oauth"], &["key"]]),
        requiring(&[]),
    ];

    let headers = cards.map(|card| card::presented(&card, Some(Path::new("agent.token"))));

    assert_eq!(
        headers,
        [
            Ok(vec![bearer()]),
            Ok(vec![key()]),
            Ok(vec![bearer(), key()]),
            Ok(vec![bearer()]),
            Ok(vec![key()]),
            Ok(Vec::new()),
        ]
    );
}

/// A card whose requirements cannot be met is unfit, naming what keeps the first from it; one
/// that could be met with a credential is unfit without one, unless it asks for nothing too.
///
/// Scenario: with a credential, cards that ask for `oauth`, for an API key in the query, and for
/// a scheme they do not declare; with none, cards that ask for a bearer, for a bearer or else
/// nothing, for `oauth` or else a bearer, and for nothing.
///
/// Expected behavior:
/// - unfit, `oauth2`; `apiKey in query`; `missing` undeclared;
/// - unfit for no credential; no header; unfit for no credential; no header.
#[test]
fn a_card_whose_requirements_cannot_be_met_is_unfit() {
    let given = [&["oauth"], &["query"], &["missing"]]
        .map(|names| card::presented(&requiring(&[names]), Some(Path::new("agent.token"))));
    let ungiven = [
        requiring(&[&["bearer"]]),
        requiring(&[&["bearer"], &[]]),
        requiring(&[&["oauth"], &["bearer"]]),
        requiring(&[]),
    ]
    .map(|card| card::presented(&card, None));

    assert_eq!(
        given,
        [
            Err(Unfit::Scheme("oauth2".to_owned())),
            Err(Unfit::Scheme("apiKey in query".to_owned())),
            Err(Unfit::Undeclared("missing".to_owned())),
        ]
    );
    assert_eq!(
        ungiven,
        [
            Err(Unfit::NoCredential),
            Ok(Vec::new()),
            Err(Unfit::NoCredential),
            Ok(Vec::new()),
        ]
    );
}

/// What a card says of its agent is said in munus's words, as a front states it at munus: what it
/// leaves empty is left unsaid, and a skill with no id is left out.
///
/// Scenario: a card with a name, a description, a version, two media types in and one out, and
/// three skills: one whole, its name not its id; one with no description, its name its id; one
/// with no id. Then a card whose description and version are empty.
///
/// Expected behavior:
/// - the name, the summary, the version and the media types are the card's;
/// - the first skill keeps its summary, name, tag and example; the second takes its name as its
///   summary and has no name of its own; the third is left out;
/// - the second card says no summary and no version.
#[test]
fn an_agent_s_card_is_said_in_munus_s_words() {
    let mut said = card(&[("http://127.0.0.1:1/a2a", "JSONRPC", "1.0")], &json!({}));
    said.description = "Translates.".to_owned();
    said.default_input_modes = vec!["text/plain".to_owned(), "text/markdown".to_owned()];
    said.default_output_modes = vec!["text/markdown".to_owned()];
    said.skills = serde_json::from_value(json!([
        { "id": "translate", "name": "Translate", "description": "Translates a text.",
          "tags": ["language"], "examples": ["translate 'bonjour'"] },
        { "id": "spell", "name": "spell", "description": "", "tags": [] },
        { "id": "", "name": "Nothing", "description": "No id.", "tags": [] }
    ]))
    .unwrap();
    let mut empty = said.clone();
    empty.description = String::new();
    empty.version = String::new();

    let purpose = serde_json::to_value(card::purpose(&said)).unwrap();
    let unsaid = serde_json::to_value(card::purpose(&empty)).unwrap();

    assert_eq!(
        purpose,
        json!({
            "name": "translator", "summary": "Translates.", "version": "1",
            "skills": [
                { "id": "translate", "summary": "Translates a text.", "name": "Translate",
                  "tags": ["language"], "examples": ["translate 'bonjour'"] },
                { "id": "spell", "summary": "spell" }
            ],
            "accepts": ["text/plain", "text/markdown"], "gives": ["text/markdown"]
        })
    );
    assert_eq!(
        (&unsaid["summary"], &unsaid["version"]),
        (&json!(null), &json!(null))
    );
}
