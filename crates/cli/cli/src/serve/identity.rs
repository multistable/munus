// SPDX-License-Identifier: Apache-2.0
//! How a server knows a call's principal: development's identity, the development token and the
//! principal the call states, or the issuers of tokens that `oidc` names; written into the start's
//! value, and read back from it.

use serde_json::{Map, Value, json};

use super::Token;
use super::settings::{Issuer, Kind, addressed};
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

    /// Returns the prefix of each issuer the identity names with no `org`, whose tokens are taken
    /// as a workload's, in their order, which the start's log says once, `issuer.unchecked`;
    /// none for development's.
    #[must_use]
    pub fn unchecked(&self) -> Vec<&str> {
        match self {
            Self::Development(_) => Vec::new(),
            Self::Issuers(issuers) => (issuers.iter())
                .filter(|issuer| issuer.unchecked())
                .map(|issuer| issuer.prefix.as_str())
                .collect(),
        }
    }

    /// Writes into `value` what the identity names, as the start's line says it: the token, or the
    /// issuers with each URL of theirs as `config show` gives it, since a setting may hold a
    /// credential there before the check refuses it.
    pub(super) fn written(&self, value: &mut Map<String, Value>) {
        match self {
            Self::Development(_) => self.whole(value),
            Self::Issuers(issuers) => {
                value.insert("issuers".to_owned(), addressed(&issued(issuers)));
            }
        }
    }

    /// Writes into `value` what the identity names as it was set, the token or the issuers, which
    /// the start's value keeps for [`Identity::shown`] to read back.
    pub(super) fn whole(&self, value: &mut Map<String, Value>) {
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

#[cfg(test)]
mod tests {
    use super::Identity;
    use crate::serve::Token;
    use crate::serve::settings::Issuer;

    /// The issuer of `prefix`, of the organisation `org` where it names one.
    fn issuer(prefix: &str, org: Option<&str>) -> Issuer {
        Issuer {
            issuer: format!("https://{prefix}.example/auth"),
            jwks: format!("https://{prefix}.example/auth/jwks.json"),
            audience: "munus-dev".to_owned(),
            prefix: prefix.to_owned(),
            org: org.map(str::to_owned),
        }
    }

    /// The start's log says, of the issuers an identity names, those named with no `org` alone, in
    /// their order, and nothing of development's.
    ///
    /// Scenario: the identity of three issuers, `pl` with no `org`, `pf` of the organisation
    /// `acme`, and `eks` with no `org`; and development's.
    ///
    /// Expected behavior:
    /// - the first gives `pl` then `eks`, never `pf`;
    /// - development's gives none.
    #[test]
    fn the_issuers_named_with_no_org_alone_go_unchecked() {
        let issuers = Identity::Issuers(vec![
            issuer("pl", None),
            issuer("pf", Some("acme")),
            issuer("eks", None),
        ]);
        let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
        let development = Identity::Development(token);

        assert_eq!(issuers.unchecked(), ["pl", "eks"]);
        assert_eq!(development.unchecked(), Vec::<&str>::new());
    }
}
