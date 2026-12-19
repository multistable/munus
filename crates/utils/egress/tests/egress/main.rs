// SPDX-License-Identifier: Apache-2.0
//! The guarded outbound call's tests, against servers on the loopback address that the tests
//! script and resolvers that the tests script: what a call carries and is answered, a redirect
//! answered and never followed, the addresses a policy allows and those refused, the connection made to the address
//! checked, and the caps on size, time and calls at once; and a secured egress, which calls
//! `https` against its trust, and `http` only to a range its policy names.

#[cfg(test)]
mod answers;
#[cfg(test)]
mod caps;
#[cfg(test)]
mod nobody;
#[cfg(test)]
mod policy;
#[cfg(test)]
mod refusals;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod secured;
