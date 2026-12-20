// SPDX-License-Identifier: Apache-2.0
//! The issuers a server trusts, as `identity.issuers` names them, and the rules the check holds
//! them to: no two share a prefix or an `iss`; each one's keys are read over `https`, or `http` on
//! `127.0.0.1` or `localhost`; and with `oidc` the owner is a principal an issuer's token names.

use std::net::Ipv4Addr;

use serde_json::Value;

use super::Settings;
use super::shown;

/// An issuer whose tokens a server takes, as `identity.issuers` names it.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::settings::Issuer;
///
/// let issuer = Issuer {
///     issuer: "https://platform.example/auth".to_owned(),
///     jwks: "https://api.example/auth/jwks.json".to_owned(),
///     audience: "munus-dev".to_owned(),
///     prefix: "pl".to_owned(),
///     org: Some("acme".to_owned()),
/// };
/// assert_eq!(issuer.prefix, "pl");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    /// Its `iss`, which a token names exactly.
    pub issuer: String,
    /// The address of its keys.
    pub jwks: String,
    /// The audience its tokens must name.
    pub audience: String,
    /// The prefix its subjects are named under.
    pub prefix: String,
    /// The organisation its tokens must name in `org`, for a platform's issuer, which mints the
    /// plane's token; none for a workload's.
    pub org: Option<String>,
}

impl Issuer {
    /// The claims a platform's issuer, named with an `org`, holds its tokens to, and an issuer
    /// named with none does not: its tokens are taken as a workload's, which assert nothing, so
    /// that none of these is checked (`docs/tokens.md`).
    pub const UNCHECKED: [&'static str; 3] = ["org", "principal_kind", "run"];

    /// Returns whether its tokens are taken as a workload's, unheld to [`Issuer::UNCHECKED`]: it
    /// names no `org`. What a token is admitted by is the same either way.
    #[must_use]
    pub const fn unchecked(&self) -> bool {
        self.org.is_none()
    }

    /// Returns the issuer that `value`, a table of `identity.issuers`, names, where it names
    /// each of its four, and its organisation where it names one.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
        Some(Self {
            issuer: text("issuer")?,
            jwks: text("jwks")?,
            audience: text("audience")?,
            prefix: text("prefix")?,
            org: text("org"),
        })
    }
}

/// Returns the change that the owner needs under `oidc` where no issuer's token can name it: a
/// principal `<prefix>:<sub>`, its prefix one of `issuers`', since a call's principal is then its
/// token's alone, and an owner no token names could never act.
pub(super) fn unnamed(settings: &Settings, issuers: &[Issuer]) -> Option<String> {
    if settings.text("identity.kind") != Some("oidc") || issuers.is_empty() {
        return None;
    }
    let owner = settings.text("owner").unwrap_or_default();
    let named = issuers.iter().any(|issuer| {
        (owner.strip_prefix(issuer.prefix.as_str()))
            .and_then(|rest| rest.strip_prefix(':'))
            .is_some_and(|sub| !sub.is_empty())
    });
    let prefixes: Vec<String> = (issuers.iter())
        .map(|issuer| format!("`{}:`", issuer.prefix))
        .collect();
    (!named).then(|| {
        format!(
            "Name as the owner the principal that an issuer's token names, `<prefix>:<sub>`, under {}: with `oidc` a call's principal is its token's, and no token names `{owner}`.",
            prefixes.join(" or ")
        )
    })
}

/// Returns the change that `issuers` need where two share a prefix, whose subjects would then
/// name one principal, or an `iss`, whose tokens would then have two prefixes: the issuer named as
/// `config show` gives it, and the two prefixes, by which a person finds it where that hides it.
pub(super) fn twice(issuers: &[Issuer]) -> Option<String> {
    let mut seen: Vec<&Issuer> = Vec::new();
    for issuer in issuers {
        if seen.iter().any(|other| other.prefix == issuer.prefix) {
            return Some(format!(
                "Give each issuer a prefix of its own: `{}` is given twice, and the subjects of its two issuers would name one principal.",
                issuer.prefix
            ));
        }
        if let Some(other) = seen.iter().find(|other| other.issuer == issuer.issuer) {
            return Some(format!(
                "Name each issuer once: `{}` is named twice, under the prefixes `{}` and `{}`, and its tokens would have two prefixes.",
                shown::issuer(&issuer.issuer),
                other.prefix,
                issuer.prefix
            ));
        }
        seen.push(issuer);
    }
    None
}

/// Returns the change that the first of `issuers` whose keys' address is not pinned needs: an
/// address in `https`, or in `http` on this machine's loopback, with no user or password in it. It
/// names the issuer as `config show` gives it, and its prefix.
pub(super) fn unpinned(issuers: &[Issuer]) -> Option<String> {
    let pinned = |jwks: &str| {
        url::Url::parse(jwks).is_ok_and(|address| {
            let plain = match address.host() {
                Some(url::Host::Ipv4(ip)) => ip == Ipv4Addr::LOCALHOST,
                Some(url::Host::Domain(name)) => name == "localhost",
                Some(url::Host::Ipv6(_)) | None => false,
            };
            let scheme = address.scheme() == "https" && address.host().is_some()
                || address.scheme() == "http" && plain;
            scheme && address.username().is_empty() && address.password().is_none()
        })
    };
    (issuers.iter().find(|issuer| !pinned(&issuer.jwks))).map(|issuer| {
        format!(
            "Give the issuer `{}`, under the prefix `{}`, a `jwks` address in `https`, or in `http` on `127.0.0.1` or `localhost`, with no user or password: keys read in plain HTTP from another machine could be anyone's.",
            shown::issuer(&issuer.issuer),
            issuer.prefix
        )
    })
}
