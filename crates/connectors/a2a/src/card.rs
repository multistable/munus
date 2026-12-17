// SPDX-License-Identifier: Apache-2.0
//! An agent's card and what it says of how to call the agent: the interface chosen, the first of
//! its `supportedInterfaces` in a binding this client speaks at `1.0` (§8.3: "The first entry ...
//! represents the preferred interface"); the header its credential goes in, as the card's first
//! security requirement names it (§7.3; §4.5: HTTP's bearer, or an API key in a header); and what
//! it says of its agent, in munus's words, which a front states as its own card at munus.

use std::time::Duration;

use a2a::{
    AgentCard, AgentSkill, SecurityScheme, TRANSPORT_PROTOCOL_HTTP_JSON, TRANSPORT_PROTOCOL_JSONRPC,
};
use egress::{Egress, Resolve};
use wire::{Purpose, Skill, Text};

use crate::Failed;

/// The version of A2A this client speaks, in the interface it calls and in `A2A-Version`.
pub const VERSION: &str = "1.0";

/// Whether a credential follows `Bearer` in its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bearer {
    /// It does: HTTP's bearer scheme.
    Said,
    /// It does not: an API key, as it is.
    Bare,
}

/// The binding an interface is called in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    /// JSON-RPC 2.0, every call a `POST` to the interface's URL (§9).
    JsonRpc,
    /// HTTP+JSON, each operation at a path of its own under the interface's URL (§11).
    Rest,
}

/// The interface an agent is called at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    /// Its URL.
    pub url: String,
    /// Its binding.
    pub binding: Binding,
}

/// Why a card cannot be fronted, in words the operator reads at start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// No interface is `JSONRPC` or `HTTP+JSON` at `1.0`: the bindings and versions it offers.
    NoInterface(Vec<String>),
    /// The security scheme its first requirement names is one this client does not present: its
    /// kind, as the card writes it.
    Scheme(String),
    /// Its first requirement names a scheme the card does not declare: its name.
    Undeclared(String),
    /// It asks for a credential, and none was given.
    NoCredential,
}

/// Returns the card at `url`, read through `egress` within `within`.
///
/// # Errors
///
/// [`Failed::Unreached`] where `egress` came to no answer; [`Failed::Refused`] for an answer of
/// another status than 200; [`Failed::NotTheShape`] for a body that is no card.
pub async fn read<R: Resolve>(
    egress: &Egress<R>,
    url: &str,
    within: Duration,
) -> Result<AgentCard, Failed> {
    let answer = (egress
        .get(url, &[("accept", "application/json")], within)
        .await)
        .map_err(Failed::Unreached)?;
    if answer.status != 200 {
        return Err(Failed::Refused {
            status: answer.status,
            said: String::from_utf8_lossy(&answer.body).into_owned(),
        });
    }
    serde_json::from_slice(&answer.body).map_err(|said| Failed::NotTheShape(said.to_string()))
}

/// Returns the interface of `card` this client calls: the first in a binding it speaks at `1.0`.
///
/// # Errors
///
/// [`Unfit::NoInterface`] where none is.
pub fn interface(card: &AgentCard) -> Result<Interface, Unfit> {
    let spoken = |binding: &str| match binding {
        TRANSPORT_PROTOCOL_JSONRPC => Some(Binding::JsonRpc),
        TRANSPORT_PROTOCOL_HTTP_JSON => Some(Binding::Rest),
        _ => None,
    };
    (card.supported_interfaces.iter())
        .filter(|interface| interface.protocol_version == VERSION)
        .find_map(|interface| {
            spoken(&interface.protocol_binding).map(|binding| Interface {
                url: interface.url.clone(),
                binding,
            })
        })
        .ok_or_else(|| {
            Unfit::NoInterface(
                (card.supported_interfaces.iter())
                    .map(|interface| {
                        format!(
                            "{} {}",
                            interface.protocol_binding, interface.protocol_version
                        )
                    })
                    .collect(),
            )
        })
}

/// Returns the header the agent's credential `secret` is presented in, as the first security
/// requirement of `card` names it; none where the card asks for none.
///
/// # Errors
///
/// An [`Unfit`] where the scheme is not one this client presents, is not declared, or asks for a
/// credential where none is given.
pub fn credential(
    card: &AgentCard,
    secret: Option<&str>,
) -> Result<Option<(String, String)>, Unfit> {
    let Some(required) =
        (card.security_requirements.iter().flatten()).find(|named| !named.is_empty())
    else {
        return Ok(None);
    };
    let mut names: Vec<&String> = required.keys().collect();
    names.sort();
    let Some(name) = names.first() else {
        return Ok(None);
    };
    let scheme = (card.security_schemes.as_ref())
        .and_then(|schemes| schemes.get(*name))
        .ok_or_else(|| Unfit::Undeclared((*name).clone()))?;
    let secret = secret.ok_or(Unfit::NoCredential)?;
    match scheme {
        SecurityScheme::HttpAuth(http) if http.scheme.eq_ignore_ascii_case("bearer") => Ok(Some((
            "authorization".to_owned(),
            format!("Bearer {secret}"),
        ))),
        SecurityScheme::HttpAuth(http) => Err(Unfit::Scheme(format!("http {}", http.scheme))),
        SecurityScheme::ApiKey(key) if key.location == "header" => {
            Ok(Some((key.name.to_ascii_lowercase(), secret.to_owned())))
        }
        SecurityScheme::ApiKey(key) => Err(Unfit::Scheme(format!("apiKey in {}", key.location))),
        SecurityScheme::OAuth2(_) => Err(Unfit::Scheme("oauth2".to_owned())),
        SecurityScheme::OpenIdConnect(_) => Err(Unfit::Scheme("openIdConnect".to_owned())),
        SecurityScheme::MutualTls(_) => Err(Unfit::Scheme("mtls".to_owned())),
    }
}

/// Returns the header the agent's credential is presented in, as the first security requirement
/// of `card` names it, and whether it follows `Bearer`; none where the card asks for none.
///
/// # Errors
///
/// As [`credential`], but for [`Unfit::NoCredential`]: no credential is read here.
pub fn presented(card: &AgentCard) -> Result<Option<(String, Bearer)>, Unfit> {
    Ok(credential(card, Some(""))?.map(|(name, value)| {
        let bearer = if value.starts_with("Bearer") {
            Bearer::Said
        } else {
            Bearer::Bare
        };
        (name, bearer)
    }))
}

/// Returns what `card` says of its agent in munus's words, as a front states it at munus for
/// whoever reads the address's card: its name, its description as the summary, its version, its
/// skills, and the media types it reads and gives by default. A text it leaves empty is left
/// unsaid, and a skill with no id is left out; a skill's own media types, which munus's card has
/// no place for, are left out too.
#[must_use]
pub fn purpose(card: &AgentCard) -> Purpose {
    let mut purpose = Purpose::default();
    purpose.name = Text::new(&card.name).ok();
    purpose.summary = Text::new(&card.description).ok();
    purpose.version = Text::new(&card.version).ok();
    purpose.skills = card.skills.iter().filter_map(skill).collect();
    purpose.accepts = texts(&card.default_input_modes);
    purpose.gives = texts(&card.default_output_modes);
    purpose
}

/// Returns `said`, a skill of an agent's card, in munus's words: its id, its description as the
/// summary, else its name, else its id; its name where it is not its id; its tags and its
/// examples. None where it has no id.
fn skill(said: &AgentSkill) -> Option<Skill> {
    let id = Text::new(&said.id).ok()?;
    let summary = [&said.description, &said.name]
        .into_iter()
        .find_map(|text| Text::new(text).ok())
        .unwrap_or_else(|| id.clone());
    let mut skill = Skill::new(id, summary);
    skill.name = Text::new(&said.name)
        .ok()
        .filter(|name| name.as_str() != said.id);
    skill.tags = texts(&said.tags);
    skill.examples = texts(said.examples.as_deref().unwrap_or_default());
    Some(skill)
}

/// Returns the texts of `said` that are not empty.
fn texts(said: &[String]) -> Vec<Text> {
    said.iter()
        .filter_map(|text| Text::new(text).ok())
        .collect()
}
