// SPDX-License-Identifier: Apache-2.0
//! An agent's card and what it says of how to call the agent: the interface chosen, the first of
//! its `supportedInterfaces` in a binding this client speaks at `1.0` (§8.3: "The first entry ...
//! represents the preferred interface"), with the tenant it names (§8.3.2); the headers its
//! credential goes in, as the first of the card's security requirements that can be met whole names
//! them (§7.3; §4.5: HTTP's bearer, or an API key in a header); and what it says of its agent, in
//! munus's words, which a front states as its own card at munus.

use std::path::Path;
use std::time::Duration;

use a2a::{
    AgentCard, AgentSkill, SecurityRequirement, SecurityScheme, TRANSPORT_PROTOCOL_HTTP_JSON,
    TRANSPORT_PROTOCOL_JSONRPC,
};
use egress::{Egress, Resolve};
use wire::{Purpose, Skill, Text};

use crate::failed::{self, Asked, Failed, On};

/// The version of A2A this client speaks, in the interface it calls and in `A2A-Version`.
pub const VERSION: &str = "1.0";

/// Whether a credential follows `Bearer` in its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    /// The tenant every request to it names, where the card gives one.
    pub tenant: Option<String>,
}

/// A header a credential goes in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Header {
    /// Its name, in lower case.
    pub name: String,
    /// Whether the credential follows `Bearer` in it.
    pub bearer: Bearer,
}

/// Why a card cannot be fronted, in words the operator reads at start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// No interface is `JSONRPC` or `HTTP+JSON` at `1.0`: the bindings and versions it offers.
    NoInterface(Vec<String>),
    /// None of its requirements can be met, and the first names a security scheme this client does
    /// not present: its kind, as the card writes it.
    Scheme(String),
    /// None can be met, and the first names a scheme the card does not declare: its name.
    Undeclared(String),
    /// It asks for a credential that could be presented, and none was given.
    NoCredential,
}

/// Returns the card at `url`, read through `egress` within `within`.
///
/// # Errors
///
/// The [`Failed`] it comes to where it is no card.
pub async fn read<R: Resolve>(
    egress: &Egress<R>,
    url: &str,
    within: Duration,
) -> Result<AgentCard, Failed> {
    let answer = egress
        .get(url, &[("accept", "application/json")], within)
        .await?;
    let asked = Asked {
        binding: Binding::Rest,
        on: On::Nothing,
        wanted: "a card",
    };
    failed::read(asked, &answer)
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
                tenant: (interface.tenant.clone()).filter(|tenant| !tenant.is_empty()),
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

/// Returns the headers the agent's credential is presented in, read from the file `given`, where
/// one is: those of every scheme the first requirement of `card` that can be met whole names, since a requirement
/// asks for all it names and a card for any one of its requirements; none where the card asks for
/// none, or where none was given and one of its requirements asks for nothing.
///
/// # Errors
///
/// An [`Unfit`] where no requirement can be met: no credential given, where one could be presented;
/// else what keeps the first from being met.
pub fn presented(card: &AgentCard, given: Option<&Path>) -> Result<Vec<Header>, Unfit> {
    let required: Vec<&SecurityRequirement> = card.security_requirements.iter().flatten().collect();
    let free = required.is_empty() || required.iter().any(|named| named.is_empty());
    let mut first = None;
    for named in required.iter().filter(|named| !named.is_empty()) {
        match headers(card, named) {
            Ok(headers) if given.is_some() => return Ok(headers),
            Ok(_) if !free => return Err(Unfit::NoCredential),
            Ok(_) => {}
            Err(unfit) => {
                first.get_or_insert(unfit);
            }
        }
    }
    match first {
        Some(unfit) if !free => Err(unfit),
        Some(_) | None => Ok(Vec::new()),
    }
}

/// Returns the headers a credential goes in to meet `required` of `card` whole, each once.
///
/// # Errors
///
/// An [`Unfit`] where a scheme it names is not one this client presents, or is not declared.
fn headers(card: &AgentCard, required: &SecurityRequirement) -> Result<Vec<Header>, Unfit> {
    let mut names: Vec<&String> = required.keys().collect();
    names.sort();
    let mut headers = (names.into_iter())
        .map(|name| {
            let scheme = (card.security_schemes.as_ref())
                .and_then(|schemes| schemes.get(name))
                .ok_or_else(|| Unfit::Undeclared(name.clone()))?;
            header(scheme)
        })
        .collect::<Result<Vec<Header>, Unfit>>()?;
    headers.sort();
    headers.dedup();
    Ok(headers)
}

/// Returns the header a credential goes in under `scheme`.
///
/// # Errors
///
/// [`Unfit::Scheme`] where it is not one this client presents.
fn header(scheme: &SecurityScheme) -> Result<Header, Unfit> {
    match scheme {
        SecurityScheme::HttpAuth(http) if http.scheme.eq_ignore_ascii_case("bearer") => {
            Ok(Header {
                name: "authorization".to_owned(),
                bearer: Bearer::Said,
            })
        }
        SecurityScheme::HttpAuth(http) => Err(Unfit::Scheme(format!("http {}", http.scheme))),
        SecurityScheme::ApiKey(key) if key.location == "header" => Ok(Header {
            name: key.name.to_ascii_lowercase(),
            bearer: Bearer::Bare,
        }),
        SecurityScheme::ApiKey(key) => Err(Unfit::Scheme(format!("apiKey in {}", key.location))),
        SecurityScheme::OAuth2(_) => Err(Unfit::Scheme("oauth2".to_owned())),
        SecurityScheme::OpenIdConnect(_) => Err(Unfit::Scheme("openIdConnect".to_owned())),
        SecurityScheme::MutualTls(_) => Err(Unfit::Scheme("mtls".to_owned())),
    }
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
