// SPDX-License-Identifier: Apache-2.0
//! The identity seam: what a call presents, and the principal the seam finds it is made by, or why it finds none, with development's own adapter.
//!
//! It is §8.1's step 1 and §12's *seam*. A call presents what its `authorization` header carries and the principal it states in
//! `munus-principal`, each as the call gave it ([`Presented`]); an adapter of the seam
//! ([`Identity`]) authenticates it and names its principal ([`Identified`]), or refuses it
//! ([`Unidentified`]). The plane knows a principal by an opaque name, and by the attributes the
//! seam asserts for the call, such as the run it acts in; an adapter that trusts
//! several issuers names each issuer's subjects under a prefix of its own, so that no two
//! issuers' subjects name one principal.
//!
//! [`Development`] is development's own adapter: the call's token must be the server's, compared
//! in a time that does not depend on where the two differ, and the principal it states is
//! believed. The adapter that verifies an issuer's tokens is another crate's, one adapter for each
//! supplier.
//!
//! No member of this crate holds or shows a token but [`Development`], whose `Debug` names no
//! byte of it, and no refusal carries one.

mod development;

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

pub use development::Development;

/// The header a call carries its credential in.
const AUTHORIZATION: &str = "authorization";

/// The header a call states its principal in.
pub const PRINCIPAL: &str = "munus-principal";

/// What a call presents to the seam: every value of its `authorization` header, and every
/// principal it states in `munus-principal`, as the call gave them.
///
/// # Examples
///
/// ```
/// use munus_identity::Presented;
///
/// let presented = Presented::new(vec![b"bearer dev_0123".to_vec()], vec![b"ana".to_vec()]);
/// assert_eq!(presented.bearer(), Some(&b"dev_0123"[..]));
/// assert_eq!(presented.stated(), Ok("ana"));
/// assert!(format!("{presented:?}").contains("authorization: 1"));
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Presented {
    /// Each value of the `authorization` header, in its order.
    authorization: Vec<Vec<u8>>,
    /// Each principal the call states, in its order.
    stated: Vec<Vec<u8>>,
}

impl Presented {
    /// Returns what a call presents: each value of its `authorization` header, and each principal
    /// it states.
    #[must_use]
    pub const fn new(authorization: Vec<Vec<u8>>, stated: Vec<Vec<u8>>) -> Self {
        Self {
            authorization,
            stated,
        }
    }

    /// Returns what a call presents, read from its headers: `values` gives every value of the header
    /// of a name, as they came. So every edge presents a call alike, whatever it adapts.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_identity::Presented;
    ///
    /// let presented = Presented::of(|name| match name {
    ///     "munus-principal" => vec![b"ana".to_vec()],
    ///     _ => Vec::new(),
    /// });
    /// assert_eq!(presented.stated(), Ok("ana"));
    /// assert!(presented.bearer().is_none());
    /// ```
    pub fn of(values: impl Fn(&str) -> Vec<Vec<u8>>) -> Self {
        Self::new(values(AUTHORIZATION), values(PRINCIPAL))
    }

    /// Returns the token the call carries as `Bearer <token>`, its one `authorization` header,
    /// its scheme read in any case as RFC 9110 allows; none where it carries none, two, or
    /// another scheme.
    #[must_use]
    pub fn bearer(&self) -> Option<&[u8]> {
        let [value] = self.authorization.as_slice() else {
            return None;
        };
        let space = value.iter().position(|byte| *byte == b' ')?;
        let (scheme, token) = value.split_at(space);
        let token = token.trim_ascii_start();
        (scheme.eq_ignore_ascii_case(b"Bearer") && !token.is_empty()).then_some(token)
    }

    /// Whether the call states a principal at all.
    #[must_use]
    pub fn states(&self) -> bool {
        !self.stated.is_empty()
    }

    /// Returns the one principal the call states.
    ///
    /// # Errors
    ///
    /// Why it states none: the header is missing, given twice, not UTF-8 text, or empty, in words.
    pub fn stated(&self) -> Result<&str, String> {
        let value = match self.stated.as_slice() {
            [value] => value,
            [] => {
                return Err(format!(
                    "missing header `{PRINCIPAL}`: a call states the principal it is made by"
                ));
            }
            [_, _, ..] => {
                return Err(format!(
                    "the header `{PRINCIPAL}` is given twice, and a call is made by one principal"
                ));
            }
        };
        let text = std::str::from_utf8(value)
            .map_err(|_| format!("the header `{PRINCIPAL}` is not UTF-8 text"))?;
        if text.is_empty() {
            return Err(format!("the header `{PRINCIPAL}` is empty"));
        }
        Ok(text)
    }
}

impl fmt::Debug for Presented {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Presented {{ authorization: {}, stated: {} }}",
            self.authorization.len(),
            self.stated.len()
        )
    }
}

/// The principal the seam found a call is made by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identified {
    /// The principal's name, opaque to the plane: as the call states it in development, and
    /// `<prefix>:<sub>` for an issuer's token.
    pub principal: String,
    /// The attributes the seam asserts for the call, by name: a platform's token's `run`, the run
    /// its agent acts in, where it is an agent's; none in development. The guards count a
    /// principal with the value of the attribute its space's charter names (§6.7).
    pub asserted: BTreeMap<String, String>,
    /// How long the credential the call carries still holds from when the seam identified it:
    /// until its expiry, within the seam's leeway; none where it never expires, as development's
    /// token. A call held open past it is answered or ended then, as a new call would be refused.
    pub lasts: Option<Duration>,
}

/// Why the seam found no principal for a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unidentified {
    /// Development's: the call carries no token, or not the server's.
    Unauthenticated,
    /// Development's: the principal the call states is missing, given twice, not UTF-8 or empty;
    /// the words say which.
    Unstated(String),
    /// An issuer's token failed this check; nothing of the token is kept.
    Refused(Check),
    /// The keys of the issuer whose `iss` this is could not be read, so no token of it can be
    /// checked.
    Unavailable(String),
}

/// The check an issuer's token failed, one word each, in the order they are made.
///
/// # Examples
///
/// ```
/// use munus_identity::Check;
///
/// assert_eq!(Check::Audience.word(), "audience");
/// assert_eq!(Check::ALL.len(), Check::WORDS.len());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// The call carries no `Bearer` token, or one that is no JWS of three parts, each base64url,
    /// its header and claims each a JSON object, its header with no `crit`.
    Form,
    /// Its header names an algorithm other than RS256 and ES256, or its key is of another kind.
    Algorithm,
    /// Its claims lack `iss`, `sub`, `aud`, `exp` or `iat`, or hold one of another type: an empty
    /// subject, a time that is no whole number of seconds, or an `org`, `principal_kind` or `run`
    /// that is no text, or an empty one; or, a platform's, its `principal_kind` is missing, is not
    /// `user`, `operator` or `agent`, or is not the kind its `sub` is written under.
    Claims,
    /// Its `iss` names no issuer the adapter trusts.
    Issuer,
    /// Its header names no `kid`, or one that its issuer's keys do not hold.
    Key,
    /// Its signature is not its key's.
    Signature,
    /// Its `aud` does not name the audience its issuer is set to require.
    Audience,
    /// Its `exp` has passed.
    Expired,
    /// Its `nbf` has not come.
    Early,
    /// Its `iat` is ahead of the server's clock.
    Issued,
    /// A platform's, its `org` is not the organisation its issuer is set to require, or it names
    /// none.
    Org,
    /// A platform's, it is an agent's and asserts no `run`, or a person's or an operator's and
    /// asserts one.
    Run,
    /// The call states a principal in `munus-principal` other than its token's.
    Principal,
}

impl Check {
    /// Every check, in the order they are made.
    pub const ALL: [Self; 13] = [
        Self::Form,
        Self::Algorithm,
        Self::Claims,
        Self::Issuer,
        Self::Key,
        Self::Signature,
        Self::Audience,
        Self::Expired,
        Self::Early,
        Self::Issued,
        Self::Org,
        Self::Run,
        Self::Principal,
    ];

    /// Every check's word, in the order they are made.
    pub const WORDS: [&'static str; 13] = [
        Self::Form.word(),
        Self::Algorithm.word(),
        Self::Claims.word(),
        Self::Issuer.word(),
        Self::Key.word(),
        Self::Signature.word(),
        Self::Audience.word(),
        Self::Expired.word(),
        Self::Early.word(),
        Self::Issued.word(),
        Self::Org.word(),
        Self::Run.word(),
        Self::Principal.word(),
    ];

    /// Returns the check's word, as a refusal names it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Algorithm => "algorithm",
            Self::Claims => "claims",
            Self::Issuer => "issuer",
            Self::Key => "key",
            Self::Signature => "signature",
            Self::Audience => "audience",
            Self::Expired => "expired",
            Self::Early => "early",
            Self::Issued => "issued",
            Self::Org => "org",
            Self::Run => "run",
            Self::Principal => "principal",
        }
    }
}

/// What [`Identity::identify`] answers: a future the server awaits, which may read an issuer's
/// keys.
pub type Identifying<'a> =
    Pin<Box<dyn Future<Output = Result<Identified, Unidentified>> + Send + 'a>>;

/// An adapter of the identity seam: it authenticates what a call presents, and names the
/// principal it is made by.
pub trait Identity: Send + Sync {
    /// Returns the principal the call that presented `presented` is made by, or why it has none.
    fn identify<'a>(&'a self, presented: &'a Presented) -> Identifying<'a>;
}
