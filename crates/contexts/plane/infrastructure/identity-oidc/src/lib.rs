// SPDX-License-Identifier: Apache-2.0
//! The identity seam over OIDC, by each issuer's keys.
//!
//! An adapter of `identity::Identity`, it verifies a call's bearer token against the keys its
//! issuer publishes, and names its principal `<prefix>:<sub>`, so that no two issuers' subjects
//! name one principal, and the run it acts in where the token asserts one.
//!
//! Each issuer is the server's settings' ([`Issuer`]): its `iss`, matched exactly; the address of
//! its key set, pinned, never found from the token; the audience it must name; its prefix; and,
//! for a platform's issuer, which mints the plane's token for people, operators and runs, the
//! organisation its tokens must name. A workload's issuer, such as a cluster's, names none, and
//! its tokens assert nothing. A token is taken only where each check holds, in this order
//! ([`identity::Check`]):
//!
//! 1. it is a JWS of three parts, base64url, its header and claims JSON objects, with no `crit`;
//! 2. its header names RS256 or ES256, and no other algorithm: not `none`, and no HMAC, so a
//!    public key is never taken for a secret;
//! 3. its `iss` is a text that names an issuer of the settings;
//! 4. its `kid` names a key of that issuer's set, of the kind its algorithm takes;
//! 5. its signature is that key's;
//! 6. its `sub` is a text that is not empty, its `exp` and `iat` and any `nbf` whole seconds,
//!    its `aud` a text or a list of texts, and any `org`, `principal_kind` or `run` a text that
//!    is not empty; a platform's token names its kind in `principal_kind`, `user`, `operator` or
//!    `agent`, the one its `sub` is written under as `<kind>:<id>`;
//! 7. its `aud` names the issuer's audience, exactly;
//! 8. its `exp` has not passed, its `nbf` has come and its `iat` is not ahead of the server's
//!    clock, each within [`LEEWAY`];
//! 9. a platform's token names the issuer's organisation in `org`, exactly;
//! 10. a platform's token asserts a `run` where its kind is `agent`, and only there;
//! 11. a principal the call states in `munus-principal`, if it states one, is its token's.
//!
//! The `run` an agent's token asserts is asserted for the call under that name, the attribute the
//! plane's guards count by; the token a platform mints is `docs/tokens.md`'s.
//!
//! An issuer's keys are read at its first token, and again once they are [`FRESH`] old, or when a
//! token names a `kid` they do not hold; never twice within [`FLOOR`], whatever asks, so that a
//! token naming keys at random costs one read a minute and no more. A read that fails leaves the
//! last keys read in use until they are [`KEPT`] old; past that, or before any read has
//! succeeded, a token of that issuer is refused as unavailable. A read follows no redirect, uses
//! no proxy, waits at most five seconds and takes at most 64 KiB.
//!
//! A read runs beside the calls, and one at a time for each issuer. A token whose key is held is
//! checked at once, once the keys are old too, with a read begun beside it; only a token whose
//! `kid` the keys lack, or whose issuer has no keys in use, waits for a read, and every such token
//! shares the one in flight. So an issuer whose keys answer slowly or not at all holds up no token
//! that its keys held can check, and no token of another issuer.
//!
//! The adapter keeps no token and says none: a refusal names the check alone.

mod keys;
mod token;

use std::fmt;
use std::time::Duration;

use identity::{Check, Identified, Identifying, Identity, Presented, Unidentified};

use crate::keys::Keys;
use crate::token::Token;

/// The skew allowed between an issuer's clock and the server's, in seconds, either way, on `exp`,
/// `nbf` and `iat`.
pub const LEEWAY: u64 = 30;

/// The least time between two reads of one issuer's keys, in seconds, whatever asks for them.
pub const FLOOR: u64 = 60;

/// How old an issuer's keys are, in seconds, before the next token of it reads them again.
pub const FRESH: u64 = 300;

/// How long the last keys read are used while they cannot be read again, in seconds from when
/// they were read.
pub const KEPT: u64 = 3_600;

/// The longest prefix, in characters.
pub const PREFIX: usize = 32;

/// Whether `prefix` is one an issuer's subjects are named under: a lowercase letter, then up to
/// [`PREFIX`] in all of lowercase letters, digits and `-`, so that `<prefix>:<sub>` is read back
/// one way.
fn prefixed(prefix: &str) -> bool {
    let mut bytes = prefix.bytes();
    prefix.len() <= PREFIX
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// An issuer the server trusts, as its settings name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    /// Its `iss`, which a token names exactly.
    pub issuer: String,
    /// The address of its key set: `https`, or `http` on this machine's loopback.
    pub jwks: String,
    /// The audience a token of it must name in `aud`.
    pub audience: String,
    /// The prefix its subjects are named under: a token's principal is `<prefix>:<sub>`.
    pub prefix: String,
    /// The organisation its tokens must name in `org`, the space's, where it is a platform's, which
    /// mints the plane's token, each naming its kind and an agent's its run; none for a workload's
    /// issuer, whose tokens assert nothing.
    pub org: Option<String>,
}

/// The clock the adapter reads: whole seconds since the Unix epoch, the host's to give.
pub type Clock = Box<dyn Fn() -> u64 + Send + Sync>;

/// The adapter: the issuers it trusts, each with its keys as last read, and its clock.
///
/// It reads keys only on the tokio runtime it is asked on: with none current, no read begins, a
/// token is checked against the keys held, or refused as unavailable where none are, and the read
/// counts as tried, so the next waits for the floor.
pub struct Oidc {
    /// Each issuer, with its keys.
    trusted: Vec<(Issuer, Keys)>,
    /// The client that reads the keys.
    client: reqwest::Client,
    /// The clock that a token's times are read against, and the keys' ages.
    clock: Clock,
}

impl Oidc {
    /// Returns the adapter that trusts `issuers`, reading the time from `clock`. Its client reads
    /// the keys through no proxy, whatever the environment's variables say, and follows no
    /// redirect.
    ///
    /// # Errors
    ///
    /// Words that name the issuer and why: a prefix that is not a lowercase letter then lowercase
    /// letters, digits and `-`, at most [`PREFIX`] long, or a key set's address of no form it
    /// takes; or why the client that reads the keys could not be made.
    pub fn new(issuers: Vec<Issuer>, clock: Clock) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(keys::WAITED)
            .build()
            .map_err(|error| format!("the client that reads the issuers' keys: {error}"))?;
        let trusted = issuers
            .into_iter()
            .map(|issuer| {
                if !prefixed(&issuer.prefix) {
                    return Err(format!(
                        "the issuer `{}`: its prefix `{}` is not a lowercase letter then up to {} lowercase letters, digits and `-`",
                        issuer.issuer,
                        issuer.prefix,
                        PREFIX - 1
                    ));
                }
                let keys = Keys::at(&issuer.jwks)
                    .map_err(|why| format!("the issuer `{}`: {why}", issuer.issuer))?;
                Ok((issuer, keys))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            trusted,
            client,
            clock,
        })
    }

    /// Returns the principal of the token that `presented` carries, or the check it failed.
    async fn identified(&self, presented: &Presented) -> Result<Identified, Unidentified> {
        let refused = Unidentified::Refused;
        let bearer = presented.bearer().ok_or(refused(Check::Form))?;
        let token = Token::read(bearer).map_err(refused)?;
        let iss = token.issuer().map_err(refused)?;
        let (issuer, keys) = (self.trusted.iter())
            .find(|(issuer, _)| issuer.issuer == iss)
            .ok_or(refused(Check::Issuer))?;
        let kid = token.kid().ok_or(refused(Check::Key))?;
        let key = keys
            .key(&self.client, kid, (self.clock)())
            .await
            .map_err(|()| Unidentified::Unavailable(issuer.issuer.clone()))?
            .ok_or(refused(Check::Key))?;
        let claims = (token.verified(&key, issuer.org.as_deref())).map_err(refused)?;
        let now = (self.clock)();
        claims.hold(&issuer.audience, now).map_err(refused)?;
        let asserted = claims.asserted(issuer.org.as_deref()).map_err(refused)?;
        let principal = format!("{}:{}", issuer.prefix, claims.subject);
        if presented.states() && presented.stated() != Ok(principal.as_str()) {
            return Err(refused(Check::Principal));
        }
        Ok(Identified {
            principal,
            asserted,
            lasts: Some(Duration::from_secs(claims.left(now))),
        })
    }
}

impl fmt::Debug for Oidc {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let issuers: Vec<&Issuer> = self.trusted.iter().map(|(issuer, _)| issuer).collect();
        formatter
            .debug_struct("Oidc")
            .field("issuers", &issuers)
            .finish_non_exhaustive()
    }
}

impl Identity for Oidc {
    fn identify<'a>(&'a self, presented: &'a Presented) -> Identifying<'a> {
        Box::pin(self.identified(presented))
    }
}
