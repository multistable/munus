// SPDX-License-Identifier: Apache-2.0
//! An agent's card (A2A 1.0, §4.4, §8): what the runtime that serves the address says it is for, in
//! A2A's words, and for each thing it leaves out, what the address's name alone gives. So an
//! address nobody described has the card of one nobody holds, and a card never says who is there.

use std::collections::HashMap;
use std::fmt::Write as _;

use a2a::{
    AgentCapabilities, AgentCard, AgentExtension, AgentInterface, AgentSkill,
    HttpAuthSecurityScheme, SecurityScheme, TRANSPORT_PROTOCOL_HTTP_JSON,
    TRANSPORT_PROTOCOL_JSONRPC,
};
use wire::{CardSeen, Skill, Text};

use crate::address::Agent;
use crate::caller::extension::Extension;
use crate::facing::{Cards, Facing};

/// What a card says of a version its runtime does not give.
const UNSTATED: &str = "unstated";

/// The media types an agent reads where its card names none: a text, and any other value of JSON.
const ACCEPTS: [&str; 2] = ["text/plain", "application/json"];

/// The media type of an agent's answers where its card names none.
const GIVES: [&str; 1] = ["text/plain"];

/// The name of the one scheme a card asks of a call: a bearer token.
const BEARER: &str = "bearer";

/// Returns the card of `agent`, whose runtime says `seen` of itself where it says anything, as
/// `facing` says the edge stands.
pub(crate) fn card(agent: &Agent, seen: Option<CardSeen>, facing: &Facing) -> AgentCard {
    let (seat, url) = (agent.seat(), agent.url(&facing.base));
    let seen = seen.unwrap_or_default();
    let extensions = extensions(&seen, facing);
    let purpose = seen.purpose;
    let said = |text: &Option<Text>| text.as_ref().map(|text| text.as_str().to_owned());
    AgentCard {
        name: said(&purpose.name).unwrap_or_else(|| seat.clone()),
        description: said(&purpose.summary).unwrap_or_else(|| {
            format!("The address {seat}, which takes messages and answers them.")
        }),
        version: said(&purpose.version).unwrap_or_else(|| UNSTATED.to_owned()),
        supported_interfaces: [TRANSPORT_PROTOCOL_JSONRPC, TRANSPORT_PROTOCOL_HTTP_JSON]
            .map(|binding| AgentInterface::new(url.as_str(), binding))
            .into(),
        capabilities: AgentCapabilities {
            streaming: Some(true),
            push_notifications: Some(false),
            extensions: Some(extensions),
            extended_agent_card: Some(false),
        },
        default_input_modes: accepts(&purpose.accepts),
        default_output_modes: listed(&purpose.gives, &GIVES),
        skills: if purpose.skills.is_empty() {
            vec![message()]
        } else {
            purpose.skills.iter().map(skill).collect()
        },
        provider: None,
        documentation_url: None,
        icon_url: None,
        security_schemes: Some(HashMap::from([(BEARER.to_owned(), bearer(facing))])),
        security_requirements: Some(vec![HashMap::from([(BEARER.to_owned(), Vec::new())])]),
        signatures: None,
    }
}

/// Returns the extensions a card declares: munus's four, none required; capabilities' `params`,
/// how the runtime that serves the address is woken as `seen` says, only where `facing` lets a
/// card be read by those the identity seam lets in, as munus's own read of a card is, and not
/// where anyone may read it.
fn extensions(seen: &CardSeen, facing: &Facing) -> Vec<AgentExtension> {
    (Extension::ALL.into_iter())
        .map(|extension| AgentExtension {
            uri: extension.uri().to_owned(),
            description: Some(extension.description().to_owned()),
            required: Some(false),
            params: match (extension, facing.cards) {
                (Extension::Capabilities, Cards::LetIn) => {
                    let params = crate::caller::extension::capabilities(seen.waking);
                    params
                        .as_object()
                        .map(|params| params.clone().into_iter().collect())
                }
                (Extension::Capabilities, Cards::Anyone)
                | (Extension::Custody | Extension::Send | Extension::Provenance, _) => None,
            },
        })
        .collect()
}

/// Returns the media types an agent reads, whose card's purpose `said` names them, or names none.
pub(crate) fn accepts(said: &[Text]) -> Vec<String> {
    listed(said, &ACCEPTS)
}

/// Returns the texts `said`, or those of `else_` where it says none: A2A asks for one at least.
fn listed(said: &[Text], else_: &[&str]) -> Vec<String> {
    if said.is_empty() {
        return else_.iter().map(|text| (*text).to_owned()).collect();
    }
    said.iter().map(|text| text.as_str().to_owned()).collect()
}

/// Returns `said`, a skill of a munus card, as A2A writes one: its id is its name and its one tag
/// where it gives neither, since A2A asks for both.
fn skill(said: &Skill) -> AgentSkill {
    let id = said.id.as_str();
    AgentSkill {
        id: id.to_owned(),
        name: (said.name.as_ref()).map_or_else(|| id.to_owned(), |name| name.as_str().to_owned()),
        description: said.summary.as_str().to_owned(),
        tags: listed(&said.tags, &[id]),
        examples: (!said.examples.is_empty()).then(|| listed(&said.examples, &[])),
        input_modes: None,
        output_modes: None,
        security_requirements: None,
    }
}

/// Returns the one skill of an agent whose card names none: every address takes a message.
fn message() -> AgentSkill {
    AgentSkill {
        id: "message".to_owned(),
        name: "Message".to_owned(),
        description: "Takes a message and answers it.".to_owned(),
        tags: vec!["message".to_owned()],
        examples: None,
        input_modes: None,
        output_modes: None,
        security_requirements: None,
    }
}

/// Returns what a card says of the token a call carries, naming the issuers it may be of.
fn bearer(facing: &Facing) -> SecurityScheme {
    let issuers: Vec<String> = (facing.issuers.iter())
        .map(|issuer| format!("`{}` for the audience `{}`", issuer.issuer, issuer.audience))
        .collect();
    SecurityScheme::HttpAuth(HttpAuthSecurityScheme {
        scheme: "Bearer".to_owned(),
        description: (!issuers.is_empty())
            .then(|| format!("A token issued by {}.", issuers.join(", or by "))),
        bearer_format: (!issuers.is_empty()).then(|| "JWT".to_owned()),
    })
}

/// Returns the tag of `card`, a card's bytes: their SHA-256, as an `ETag` writes it.
pub(crate) fn tag(card: &str) -> String {
    let mut tag = String::from("\"");
    for byte in hmac_sha256::Hash::hash(card.as_bytes()) {
        // A write to a `String` never fails.
        let _ = write!(tag, "{byte:02x}");
    }
    tag.push('"');
    tag
}
