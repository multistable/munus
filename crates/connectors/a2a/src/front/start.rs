// SPDX-License-Identifier: Apache-2.0
//! A front's start: the policy its calls are held to, the card read once, and the agent at the
//! interface the card names, its credential read from its file at each call where the card asks
//! for one. Whatever keeps the agent from being fronted is refused `agent_unfit`, saying why and
//! naming what, never a secret: a card that asks for a credential, started with no
//! `--agent-token`, is refused naming that option.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use cli::bound::address;
use cli::front::Fronting;
use egress::{Caps, Connect, Direct, Egress, Policy, Resolve, Trust};
use wire::{Refusal, Text};

use crate::binding::Binding;
use crate::card::{self, Unfit};
use crate::{Agent, Failed, Presenting};

/// The time a read or a cancel of a task is given, and the read of the card; a message is given as
/// long as its answer is wanted.
const WITHIN: Duration = Duration::from_secs(30);

/// The caps the calls to the agent are held to: an answer as large as munus takes a call's body,
/// so that what munus could keep of it is not refused here; and a call at once for each task
/// held at the agent, at most `--at-once`'s 64, so that messages long in answer hold up no other.
const CAPS: Caps = Caps {
    largest: wire::BODY_BOUND,
    ..Caps::STANDARD
};

/// What the front says of the agent at start: its name and the binding it is called in, in the
/// log; and what its card says of it, stated at munus as the card of the front's registration.
pub(crate) struct Card {
    /// The agent's name, as its card gives it.
    pub(crate) name: String,
    /// The binding, as A2A names it.
    pub(crate) binding: String,
    /// What its card says of it, in munus's words.
    pub(crate) purpose: wire::Purpose,
}

/// Returns the policy a front's calls are held to: the ranges of `allow`, and each address the
/// host of `card`, the card's URL, resolves to now by `resolver`, since its operator named that
/// host: the loopback ones over either scheme, since they never leave the machine; the others only
/// where the card is `https`, and then over `https` alone, so that the agent's credential goes in
/// clear to no address but the machine's own and those `allow` names. A host that later resolves elsewhere is held to the policy at each call, as any other.
///
/// # Errors
///
/// `agent_unfit`, `address`, naming a range that is no range; `unreached` for a URL with no host,
/// or a host that resolves to no address.
pub async fn policy<R: Resolve>(
    card: &str,
    allow: &[String],
    resolver: &R,
) -> Result<Policy, Box<Refusal>> {
    let mut ranges: Vec<String> = allow.to_vec();
    let mut secured = Vec::new();
    let plain = card.starts_with("http://");
    for address in resolved(card, resolver).await? {
        if address.ip().is_loopback() {
            ranges.push(address.ip().to_string());
        } else if !plain {
            secured.push(address.ip());
        }
    }
    let named: Vec<&str> = ranges.iter().map(String::as_str).collect();
    let read = Policy::read(&named).map_err(|unread| unfit("address", &unread.0))?;
    Ok(read.securing(&secured))
}

/// Returns the addresses the host of `url` resolves to by `resolver`.
async fn resolved<R: Resolve>(url: &str, resolver: &R) -> Result<Vec<SocketAddr>, Box<Refusal>> {
    let parsed = url::Url::parse(url).map_err(|_| unfit("unreached", "the URL"))?;
    let host = (parsed.host_str())
        .map(|host| {
            host.trim_start_matches('[')
                .trim_end_matches(']')
                .to_owned()
        })
        .ok_or_else(|| unfit("unreached", "the URL's host"))?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let found = (resolver.resolve(&host, port).await).map_err(|_| unfit("unreached", &host))?;
    if found.is_empty() {
        return Err(unfit("unreached", &host));
    }
    Ok(found)
}

/// Returns the agent `start` fronts, at the interface its card names, and what the front says of
/// it: the card read once through a secured egress under [`policy`], the interface's addresses
/// each checked against it, and the credential's headers chosen.
///
/// # Errors
///
/// `agent_unfit`, as its `why` says.
pub(crate) async fn agent(start: &Fronting) -> Result<(Agent, Card), Box<Refusal>> {
    let (agent, card, binding) = reached(
        &start.card,
        &start.allow,
        start.agent_token.clone(),
        egress::System,
    )
    .await?;
    let purpose = card::purpose(&card);
    Ok((
        agent,
        Card {
            name: card.name,
            binding,
            purpose,
        },
    ))
}

/// Returns the agent whose card is at `card`, as a front's start reads it, its addresses resolved by
/// `resolver`, with its card and its binding, its credential read from `token` at each call where
/// the card asks for one; a card that asks for none needs no `token`.
///
/// # Errors
///
/// `agent_unfit`, as its `why` says.
pub async fn reached<R: Resolve>(
    card: &str,
    allow: &[String],
    token: Option<PathBuf>,
    resolver: R,
) -> Result<(Agent<R>, a2a::AgentCard, String), Box<Refusal>> {
    reached_by(card, allow, token, resolver, Arc::new(Direct)).await
}

/// As [`reached`], each connection opened by `connector`: a test's, which proves which addresses
/// were asked to be connected, so that none off the machine is reached whatever the code does.
///
/// # Errors
///
/// As [`reached`].
pub async fn reached_by<R: Resolve>(
    card: &str,
    allow: &[String],
    token: Option<PathBuf>,
    resolver: R,
    connector: Arc<dyn Connect>,
) -> Result<(Agent<R>, a2a::AgentCard, String), Box<Refusal>> {
    let policy = policy(card, allow, &resolver).await?;
    let named: Vec<&str> = allow.iter().map(String::as_str).collect();
    let allowed = Policy::read(&named).map_err(|unread| unfit("address", &unread.0))?;
    let egress = Egress::resolving(policy.clone(), CAPS, resolver)
        .secured(&Trust::Platform)
        .map_err(|_| unfit("unreached", "the platform's roots"))?
        .connecting(connector);
    let read = card::read(&egress, card, WITHIN).await;
    // Never a user, a password or a query in it, which may hold a credential.
    let shown = address::redacted(card).unwrap_or_else(|| address::NO_URL.to_owned());
    let card = read.map_err(|failed| match failed {
        Failed::Barred(address) => unfit("address", &address.to_string()),
        Failed::Unknown | Failed::ForGood(_) | Failed::Credential(_) | Failed::Away(_) => {
            unfit("unreached", &shown)
        }
    })?;
    let interface = card::interface(&card).map_err(|why| unfitted(&why))?;
    for address in resolved(&interface.url, egress.resolver()).await? {
        if !policy.allows(address.ip()) || refused_plain(&interface.url, address.ip(), &allowed) {
            return Err(unfit("address", &address.ip().to_string()));
        }
    }
    let headers = card::presented(&card, token.as_deref()).map_err(|why| unfitted(&why))?;
    let binding = match interface.binding {
        Binding::JsonRpc => a2a::TRANSPORT_PROTOCOL_JSONRPC,
        Binding::Rest => a2a::TRANSPORT_PROTOCOL_HTTP_JSON,
    }
    .to_owned();
    let mut agent = Agent::new(Arc::new(egress), interface, Vec::new(), WITHIN);
    if let Some(token) = token.filter(|_| !headers.is_empty()) {
        if read_token(&token).is_none() {
            return Err(unfit("credential", &token.to_string_lossy()));
        }
        agent = agent.presenting(Presenting {
            headers,
            read: Arc::new(move || read_token(&token)),
        });
    }
    Ok((agent, card, binding))
}

/// Whether `url` is `http` to `address` that is not loopback and that no range of `allowed`, the
/// operator's `--allow`, names: over `http`, the agent's credential goes in clear, so only to the
/// machine itself or where the operator said so.
fn refused_plain(url: &str, address: IpAddr, allowed: &Policy) -> bool {
    url.starts_with("http://") && !address.is_loopback() && !allowed.names(address)
}

/// Returns the agent's credential, read from `file` now: its first line, the white space round
/// it left out; none where the file cannot be read or holds none.
fn read_token(file: &PathBuf) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let line = text.lines().next()?.trim().to_owned();
    (!line.is_empty()).then_some(line)
}

/// Returns the refusal `agent_unfit` that `why` says.
fn unfitted(why: &Unfit) -> Box<Refusal> {
    match why {
        Unfit::NoInterface(offered) => unfit("no_interface", &offered.join(", ")),
        Unfit::Scheme(scheme) => unfit("scheme", scheme),
        Unfit::Undeclared(name) => unfit("scheme", name),
        Unfit::NoCredential => unfit("credential", "--agent-token"),
    }
}

/// Returns the refusal `agent_unfit`, `why`, naming `named`, cut to a text where it is long.
pub(crate) fn unfit(why: &str, named: &str) -> Box<Refusal> {
    let cut: String = named.chars().take(120).collect();
    let text = |said: &str| Text::new(said).or_else(|_| Text::new("-"));
    match (text(why), text(&cut)) {
        (Ok(why), Ok(named)) => Box::new(Refusal::agent_unfit(&why, &named)),
        (Err(_), _) | (_, Err(_)) => Box::new(Refusal::internal_error()),
    }
}
