// SPDX-License-Identifier: Apache-2.0
//! How a server knows a call's principal: development's identity, the development token and the
//! principal the call states, or the issuers of tokens that `oidc` names; written into the start's
//! value, and read back from it.

use serde_json::{Map, Value, json};

use super::Token;
use super::settings::{Issuer, Kind};
use crate::Error;

/// How a server knows a call's principal.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::Identity;
///
/// assert_eq!(Identity::Issuers(Vec::new()).kind(), "oidc");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    /// Development's: a call carries this token, and the principal it states is believed.
    Development(Token),
    /// An issuer's token names it, its principal `<prefix>:<sub>`.
    Issuers(Vec<Issuer>),
}

impl Identity {
    /// Returns the identity's kind, as `identity.kind` takes it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Development(_) => "development",
            Self::Issuers(_) => "oidc",
        }
    }

    /// Writes into `value` what the identity names: the token, or the issuers.
    pub(super) fn written(&self, value: &mut Map<String, Value>) {
        match self {
            Self::Development(token) => value.insert("token".to_owned(), json!(token.as_str())),
            Self::Issuers(issuers) => value.insert("issuers".to_owned(), issued(issuers)),
        };
    }
}

/// Returns `issuers` as `identity.issuers` writes them.
fn issued(issuers: &[Issuer]) -> Value {
    let issuer = |issuer: &Issuer| {
        let mut written = json!({
            "issuer": issuer.issuer,
            "jwks": issuer.jwks,
            "audience": issuer.audience,
            "prefix": issuer.prefix,
        });
        if let (Some(org), Some(table)) = (&issuer.org, written.as_object_mut()) {
            table.insert("org".to_owned(), json!(org));
        }
        written
    };
    Value::Array(issuers.iter().map(issuer).collect())
}

impl Identity {
    /// Returns the identity that `start`, the leaf's result under `serve`, gives: development's,
    /// with `token`, where its run made or kept one; else the issuers it names.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] where it names neither, or issuers of another shape than the setting
    /// takes, which the leaf's run never gives: a fault of the program.
    pub(super) fn shown(start: &Value, token: Option<Token>) -> Result<Self, Error> {
        match (token, start.get("issuers")) {
            (Some(token), _) => Ok(Self::Development(token)),
            (None, Some(issuers)) => Ok(Self::Issuers(
                (Kind::Issuers.value(issuers).ok_or(Error::Json)?.as_array())
                    .map_or_else(Vec::new, |issuers| {
                        issuers.iter().filter_map(Issuer::read).collect()
                    }),
            )),
            (None, None) => Err(Error::Json),
        }
    }
}
