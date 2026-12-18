// SPDX-License-Identifier: Apache-2.0
//! The identity seam's adapter that a start's settings name: development's, or the OIDC adapter
//! over the issuers they trust.

use std::sync::Arc;

use cli::serve::Identity;
use identity_oidc::{Issuer, Oidc};
use machine::Development;

use super::clock;

/// Returns the identity seam's adapter that `identity` names: development's, over its token; or
/// the OIDC adapter over its issuers, on the system's clock.
///
/// # Errors
///
/// The OIDC adapter's words, naming the issuer and why, where it cannot be made: a prefix or an
/// address of keys that the settings' check has refused before, or a client it could not make.
pub fn identified(identity: &Identity) -> Result<Arc<dyn machine::Identity>, String> {
    Ok(match identity {
        Identity::Development(token) => Arc::new(Development::new(token.as_str())),
        Identity::Issuers(issuers) => {
            Arc::new(Oidc::new(trusted(issuers), Box::new(clock::seconds))?)
        }
    })
}

/// Returns the adapter's issuers that `issuers`, as the settings name them, are: each its `iss`,
/// the address of its keys, its audience, its prefix and the organisation its tokens must name.
pub fn trusted(issuers: &[cli::serve::settings::Issuer]) -> Vec<Issuer> {
    (issuers.iter())
        .map(|issuer| Issuer {
            issuer: issuer.issuer.clone(),
            jwks: issuer.jwks.clone(),
            audience: issuer.audience.clone(),
            prefix: issuer.prefix.clone(),
            org: issuer.org.clone(),
        })
        .collect()
}
