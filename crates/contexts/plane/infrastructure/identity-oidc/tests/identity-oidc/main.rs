// SPDX-License-Identifier: Apache-2.0
//! The OIDC adapter's tests, each against fixture issuers of the two shapes munus is set to trust,
//! with keys made by the test and served on the loopback address: a platform's (ES256, `iss`
//! `https://platform.example/auth`, its key set at an address of its own, `aud` `munus-dev`) and an EKS
//! cluster's (RS256, `iss` an OIDC address, `sub` a service account's). Each check a token fails;
//! the tokens a platform mints for the plane, a person's, an operator's and a run's, in its
//! organisation; and the reads of an issuer's keys: their floor, their freshness, the keys kept
//! while a read fails, and a read that hangs, which holds up no call that can be answered without
//! it.

#[cfg(test)]
mod checks;
#[cfg(test)]
mod driven;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod platform;
