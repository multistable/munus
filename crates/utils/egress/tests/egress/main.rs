// SPDX-License-Identifier: Apache-2.0
//! The guarded outbound call's tests, against servers on the loopback address that the tests
//! script and resolvers that the tests script: what a call carries and is answered, a redirect
//! answered and never followed, the addresses a policy allows and those refused, the connection made to the address
//! checked, and the caps on size, time and calls at once; and a secured egress, which calls
//! `https` against its trust, and `http` only to a private address its policy names; the address
//! a call connects to, through a connector the tests script; and a host's spellings of an
//! address, read alike before a call and at it.

#[cfg(test)]
mod answers;
#[cfg(test)]
mod caps;
#[cfg(test)]
mod connect;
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
#[cfg(test)]
mod spelled;
#[cfg(test)]
mod tls;
