// SPDX-License-Identifier: Apache-2.0
//! A card: read whole by a `GET` of its URL; the interface chosen, the first in a binding the client
//! speaks at `1.0`; and the header the agent's credential goes in, as its first security
//! requirement names it.

use munus_a2a::a2a::AgentCard;
use munus_a2a::{Binding, Interface, Unfit, card};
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
/// - the second is refused 404.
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
        missing.map_err(|failed| matches!(failed, munus_a2a::Failed::Refused { status: 404, .. })),
        Err(true)
    );
}

/// The interface called is the card's first in a binding the client speaks at `1.0`; a card with
/// none is unfit, naming what it offers.
///
/// Scenario: a card whose interfaces are gRPC at 1.0, JSON-RPC at 0.3, HTTP+JSON at 1.0 and
/// JSON-RPC at 1.0; and one whose only interface is gRPC at 1.0.
///
/// Expected behavior:
/// - the first's is HTTP+JSON at its URL;
/// - the second is unfit, offering `GRPC 1.0`.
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

    let chosen = card::interface(&many);
    let none = card::interface(&grpc);

    assert_eq!(
        chosen,
        Ok(Interface {
            url: "http://agents.example/rest".to_owned(),
            binding: Binding::Rest
        })
    );
    assert_eq!(none, Err(Unfit::NoInterface(vec!["GRPC 1.0".to_owned()])));
}

/// The credential goes in the header the card's first security requirement names: HTTP's bearer
/// in `authorization`, an API key in its header; a card that asks for none has none; any other
/// scheme, one undeclared, or a credential asked for and not given, is unfit.
///
/// Scenario: cards that require a bearer, an API key in the header `X-Agent-Key`, OAuth 2, a
/// scheme they do not declare, and nothing; each given the secret `s3cret`, and the bearer's
/// given none.
///
/// Expected behavior:
/// - `authorization: Bearer s3cret`; `x-agent-key: s3cret`; unfit `oauth2`; unfit, `missing`
///   undeclared; none; and unfit, no credential.
#[test]
fn the_credential_goes_in_the_header_its_first_requirement_names() {
    let requiring = |name: &str, scheme: serde_json::Value| {
        let security = json!({
            "securitySchemes": { name: scheme },
            "securityRequirements": [{ "schemes": { name: { "list": [] } } }]
        });
        card(
            &[("http://agents.example/rpc", "JSONRPC", "1.0")],
            &security,
        )
    };
    let bearer = requiring(
        "bearer",
        json!({ "httpAuthSecurityScheme": { "scheme": "Bearer" } }),
    );
    let key = requiring(
        "key",
        json!({ "apiKeySecurityScheme": { "location": "header", "name": "X-Agent-Key" } }),
    );
    let oauth = requiring(
        "oauth",
        json!({ "oauth2SecurityScheme": { "flows": { "clientCredentials": { "tokenUrl": "https://auth.example/token", "scopes": {} } } } }),
    );
    let mut undeclared = requiring(
        "missing",
        json!({ "httpAuthSecurityScheme": { "scheme": "Bearer" } }),
    );
    undeclared.security_schemes = None;
    let open = card(
        &[("http://agents.example/rpc", "JSONRPC", "1.0")],
        &json!({}),
    );

    let headers = [&bearer, &key, &oauth, &undeclared, &open]
        .map(|card| card::credential(card, Some("s3cret")));
    let ungiven = card::credential(&bearer, None);

    assert_eq!(
        headers,
        [
            Ok(Some((
                "authorization".to_owned(),
                "Bearer s3cret".to_owned()
            ))),
            Ok(Some(("x-agent-key".to_owned(), "s3cret".to_owned()))),
            Err(Unfit::Scheme("oauth2".to_owned())),
            Err(Unfit::Undeclared("missing".to_owned())),
            Ok(None),
        ]
    );
    assert_eq!(ungiven, Err(Unfit::NoCredential));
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
