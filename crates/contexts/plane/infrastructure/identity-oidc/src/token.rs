// SPDX-License-Identifier: Apache-2.0
//! A token as the adapter reads it: a JWS in its compact form, its header read for its algorithm
//! and its key, its claims for its issuer before its signature is checked, and for the rest only
//! after.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use identity::Check;
use serde_json::{Map, Value};

use crate::LEEWAY;
use crate::keys::{Algorithm, Key};

/// A token read but not yet verified: its algorithm, its key's id, its claims, and what its
/// signature signs.
pub(crate) struct Token {
    /// The algorithm its header names, one of the two taken.
    algorithm: Algorithm,
    /// The `kid` its header names, where it names one as a text.
    kid: Option<String>,
    /// Its claims, unverified.
    claims: Map<String, Value>,
    /// Its header and claims as the issuer wrote them, joined by `.`: what the signature signs.
    signed: Vec<u8>,
    /// Its signature.
    signature: Vec<u8>,
}

/// The claims of a token whose signature holds, read into their types.
pub(crate) struct Claims {
    /// Its subject.
    pub(crate) subject: String,
    /// The audiences it names.
    audiences: Vec<String>,
    /// When it expires.
    expires: u64,
    /// When it was issued.
    issued: u64,
    /// When it is valid from, where it says.
    from: Option<u64>,
    /// The organisation it names, where it names one.
    org: Option<String>,
    /// The kind of principal it is, where it says: one of [`KINDS`], `agent` for one acting in a
    /// run.
    kind: Option<String>,
    /// The run it asserts, where it asserts one.
    run: Option<String>,
}

/// The kinds of principal a platform's token names, as its `principal_kind` and as its `sub`'s
/// `<kind>:<id>`: a person, an operator, and an agent acting in a run.
const KINDS: [&str; 3] = ["user", "operator", "agent"];

/// The kind of principal whose token, and whose alone, asserts the run it acts in.
const AGENT: &str = "agent";

/// The claim a token asserts the run it acts in by, and the attribute it is asserted under.
const RUN: &str = "run";

impl Token {
    /// Returns the token that `bytes` write.
    ///
    /// # Errors
    ///
    /// [`Check::Form`] where it is no JWS of three parts, base64url, its header and claims JSON
    /// objects, or its header names `crit`; [`Check::Algorithm`] where its header names no
    /// algorithm, or another than RS256 and ES256.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, Check> {
        let mut parts = bytes.split(|byte| *byte == b'.');
        let (Some(header), Some(claims), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Check::Form);
        };
        let header = object(header)?;
        if header.contains_key("crit") {
            return Err(Check::Form);
        }
        let algorithm = match header.get("alg").and_then(Value::as_str) {
            Some("RS256") => Algorithm::Rs256,
            Some("ES256") => Algorithm::Es256,
            Some(_) | None => return Err(Check::Algorithm),
        };
        let kid = header.get("kid").and_then(Value::as_str).map(str::to_owned);
        let signed_length = bytes.len() - signature.len() - 1;
        Ok(Self {
            algorithm,
            kid,
            claims: object(claims)?,
            signed: bytes.get(..signed_length).ok_or(Check::Form)?.to_vec(),
            signature: URL_SAFE_NO_PAD.decode(signature).map_err(|_| Check::Form)?,
        })
    }

    /// Returns the issuer its claims name, unverified: which issuer's keys check it.
    ///
    /// # Errors
    ///
    /// [`Check::Claims`] where `iss` is no text.
    pub(crate) fn issuer(&self) -> Result<&str, Check> {
        self.claims
            .get("iss")
            .and_then(Value::as_str)
            .ok_or(Check::Claims)
    }

    /// Returns the `kid` its header names, where it names one.
    pub(crate) fn kid(&self) -> Option<&str> {
        self.kid.as_deref()
    }

    /// Returns its claims, once its signature is found to be `key`'s, and, where its issuer is a
    /// platform's, named with an organisation `org`, its kind is found to be its subject's.
    ///
    /// # Errors
    ///
    /// [`Check::Algorithm`] where `key` is of another algorithm than its header names;
    /// [`Check::Signature`] where its signature is not `key`'s; [`Check::Claims`] where a claim
    /// is missing or of another type, or a platform's token names no kind of [`KINDS`], or
    /// another than its `sub` is written under.
    pub(crate) fn verified(&self, key: &Key, org: Option<&str>) -> Result<Claims, Check> {
        if key.algorithm != self.algorithm {
            return Err(Check::Algorithm);
        }
        if !key.verifies(&self.signed, &self.signature) {
            return Err(Check::Signature);
        }
        let time = |name: &str| self.claims.get(name).map(Value::as_u64);
        let text = |name: &str| match self.claims.get(name) {
            None => Ok(None),
            Some(Value::String(text)) if !text.is_empty() => Ok(Some(text.clone())),
            Some(_) => Err(Check::Claims),
        };
        let subject = (self.claims.get("sub").and_then(Value::as_str))
            .filter(|subject| !subject.is_empty())
            .ok_or(Check::Claims)?;
        let kind = text("principal_kind")?;
        if org.is_some() && !kinded(subject, kind.as_deref()) {
            return Err(Check::Claims);
        }
        let audiences = match self.claims.get("aud") {
            Some(Value::String(audience)) => vec![audience.clone()],
            Some(Value::Array(audiences)) => audiences
                .iter()
                .map(|audience| audience.as_str().map(str::to_owned))
                .collect::<Option<_>>()
                .ok_or(Check::Claims)?,
            Some(_) | None => return Err(Check::Claims),
        };
        Ok(Claims {
            subject: subject.to_owned(),
            audiences,
            expires: time("exp").flatten().ok_or(Check::Claims)?,
            issued: time("iat").flatten().ok_or(Check::Claims)?,
            from: time("nbf")
                .map(|from| from.ok_or(Check::Claims))
                .transpose()?,
            org: text("org")?,
            kind,
            run: text(RUN)?,
        })
    }
}

impl Claims {
    /// Checks that the claims name `audience`, and that at `now` the token has not expired, is
    /// valid, and was not issued ahead of the clock, each within [`LEEWAY`].
    ///
    /// # Errors
    ///
    /// [`Check::Audience`], [`Check::Expired`], [`Check::Early`] or [`Check::Issued`], the first
    /// that fails.
    pub(crate) fn hold(&self, audience: &str, now: u64) -> Result<(), Check> {
        if !self.audiences.iter().any(|named| named == audience) {
            return Err(Check::Audience);
        }
        if now >= self.expires.saturating_add(LEEWAY) {
            return Err(Check::Expired);
        }
        if self
            .from
            .is_some_and(|from| from > now.saturating_add(LEEWAY))
        {
            return Err(Check::Early);
        }
        if self.issued > now.saturating_add(LEEWAY) {
            return Err(Check::Issued);
        }
        Ok(())
    }
}

impl Claims {
    /// Returns how many seconds from `now` the token still holds: until its expiry, within
    /// [`LEEWAY`], at which [`Claims::hold`] refuses it.
    pub(crate) const fn left(&self, now: u64) -> u64 {
        self.expires.saturating_add(LEEWAY).saturating_sub(now)
    }

    /// Returns the attributes the claims assert: of a platform's token, its issuer named with the
    /// organisation `org`, the run an agent's asserts, under `run`, once they name `org`; of any
    /// other issuer's, none.
    ///
    /// # Errors
    ///
    /// [`Check::Org`] where `org` is some and the claims name another or none; [`Check::Run`]
    /// where they are an agent's and assert no run, or another's and assert one.
    pub(crate) fn asserted(&self, org: Option<&str>) -> Result<BTreeMap<String, String>, Check> {
        let Some(org) = org else {
            return Ok(BTreeMap::new());
        };
        if self.org.as_deref() != Some(org) {
            return Err(Check::Org);
        }
        match (self.kind.as_deref() == Some(AGENT), &self.run) {
            (true, Some(run)) => Ok(BTreeMap::from([(RUN.to_owned(), run.clone())])),
            (false, None) => Ok(BTreeMap::new()),
            (true, None) | (false, Some(_)) => Err(Check::Run),
        }
    }
}

/// Returns whether `kind` is one of [`KINDS`] and the one `subject` is written under, as
/// `<kind>:<id>` with an id that is not empty.
fn kinded(subject: &str, kind: Option<&str>) -> bool {
    let written = subject.split_once(':').filter(|(_, id)| !id.is_empty());
    kind.is_some_and(|kind| KINDS.contains(&kind) && written.is_some_and(|(of, _)| of == kind))
}

/// Returns the JSON object that `part`, base64url with no padding, writes.
fn object(part: &[u8]) -> Result<Map<String, Value>, Check> {
    let bytes = URL_SAFE_NO_PAD.decode(part).map_err(|_| Check::Form)?;
    match serde_json::from_slice(&bytes) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(_) | Err(_) => Err(Check::Form),
    }
}

#[cfg(test)]
mod tests {
    use identity::Check;

    use super::{Claims, LEEWAY};

    /// Returns claims for `munus-dev`, issued at 1000, expiring at 2000, valid from `from`.
    fn claims(from: Option<u64>) -> Claims {
        Claims {
            subject: "operator:7".to_owned(),
            audiences: vec!["munus-dev".to_owned()],
            expires: 2_000,
            issued: 1_000,
            from,
            org: None,
            kind: None,
            run: None,
        }
    }

    /// A token's times hold within the leeway on each side, and fail one second past it.
    ///
    /// Scenario: claims issued at 1000, expiring at 2000, valid from 1500 where they say, held at
    /// the edges of each time with the leeway of 30 seconds.
    ///
    /// Expected behavior:
    /// - at 2029 they hold, at 2030 they are `Expired`;
    /// - valid from 1500, at 1470 they hold, at 1469 they are `Early`;
    /// - at 970 they hold, at 969 they are `Issued`.
    #[test]
    fn a_token_s_times_hold_within_the_leeway_and_fail_past_it() {
        let held = |claims: &Claims, now: u64| claims.hold("munus-dev", now);

        assert_eq!(held(&claims(None), 2_000 + LEEWAY - 1), Ok(()));
        assert_eq!(held(&claims(None), 2_000 + LEEWAY), Err(Check::Expired));
        assert_eq!(held(&claims(Some(1_500)), 1_500 - LEEWAY), Ok(()));
        assert_eq!(
            held(&claims(Some(1_500)), 1_500 - LEEWAY - 1),
            Err(Check::Early)
        );
        assert_eq!(held(&claims(None), 1_000 - LEEWAY), Ok(()));
        assert_eq!(held(&claims(None), 1_000 - LEEWAY - 1), Err(Check::Issued));
    }

    /// An audience is named exactly: no other case, no prefix, no suffix.
    ///
    /// Scenario: claims for `munus-dev` held for `munus-dev`, `munus-DEV`, `munus` and
    /// `munus-dev2`.
    ///
    /// Expected behavior:
    /// - the first holds; the others are `Audience`.
    #[test]
    fn an_audience_is_named_exactly() {
        let claims = claims(None);
        let held = |audience: &str| claims.hold(audience, 1_500);

        assert_eq!(held("munus-dev"), Ok(()));
        for other in ["munus-DEV", "munus", "munus-dev2"] {
            assert_eq!(held(other), Err(Check::Audience), "{other}");
        }
    }
}
