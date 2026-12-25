// SPDX-License-Identifier: Apache-2.0
//! What the server refuses a call for, each with the status of the answer's line and the wire's
//! refusal that its problem carries: one table, so that a problem's own status is always its
//! line's.
//!
//! The plane's refusal of an act or a signal is 409, and so is a check that refuses where the act
//! it stopped words it by a reason. What the machine took to no answer is answered by what it says:
//! a check that refuses in a form, `malformed` 400; not built 501, whatever the call, and never as
//! though nothing changed;
//! a store that did not answer, or a commit whose answer was lost, 503, the one status of the code
//! `transient`, as a wait the server holds no room for, `busy`; a fault 500.

use hyper::StatusCode;
use machine::{Check, Failed, Refuses, Unidentified, Worded};
use wire::{Refusal, Text};

use crate::bounds::{ECHO, SAID, cut};

/// What the server refuses a call for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The call names another host than this machine's loopback address.
    ForeignHost,
    /// The call carries no token, or another than the server's development token.
    Unauthenticated,
    /// The call's token failed this check of the identity seam's.
    Token(Check),
    /// The keys of the issuer whose `iss` this is could not be read.
    Keys(String),
    /// No route has the call's path, written as it came.
    UnknownRoute(String),
    /// The route takes another method than the call's, written as it came.
    WrongMethod {
        /// The call's method.
        method: String,
        /// The one method the route takes, which `Allow` names.
        allowed: &'static str,
    },
    /// The call's body is longer than the bound, in bytes.
    TooLarge(usize),
    /// The call is not in its route's form: what the reader said of it.
    Malformed(String),
    /// The server serves no space of the name the route gives, as it came.
    UnknownSpace(String),
    /// The plane has not built what the call asks for, in its own words.
    NotBuilt(String),
    /// The store did not answer, or a commit's answer was lost.
    Unavailable,
    /// The wait was not held, for this reason: the waits hold their whole share of the connections,
    /// or the server drains.
    Busy(listen::Unheld),
    /// A fault, whose words the answer does not carry.
    Fault,
    /// The plane refused the act or the signal, by the guard `rule` where one did.
    Plane {
        /// The plane's refusal.
        refusal: Box<Refusal>,
        /// The guard that refused, where one did.
        rule: Option<Text>,
    },
}

impl Refused {
    /// Returns the status of the answer's line, which its problem says too.
    pub(crate) const fn status(&self) -> StatusCode {
        match self {
            Self::ForeignHost => StatusCode::MISDIRECTED_REQUEST,
            Self::Unauthenticated | Self::Token(_) => StatusCode::UNAUTHORIZED,
            Self::UnknownRoute(_) | Self::UnknownSpace(_) => StatusCode::NOT_FOUND,
            Self::WrongMethod { .. } => StatusCode::METHOD_NOT_ALLOWED,
            Self::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Malformed(_) => StatusCode::BAD_REQUEST,
            Self::NotBuilt(_) => StatusCode::NOT_IMPLEMENTED,
            Self::Unavailable | Self::Busy(_) | Self::Keys(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Fault => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Plane { .. } => StatusCode::CONFLICT,
        }
    }

    /// Returns the wire's refusal that the problem carries, and the guard that refused where one
    /// did; a caller's text echoed as it came, cut to its bound.
    pub(crate) fn refusal(self) -> (Refusal, Option<Text>) {
        let refusal = match self {
            Self::ForeignHost => Refusal::foreign_host(),
            Self::Unauthenticated => Refusal::unauthenticated(),
            Self::Token(check) => echoed(check.word(), ECHO, Refusal::token_refused),
            Self::Keys(issuer) => echoed(&issuer, ECHO, Refusal::keys_unavailable),
            Self::UnknownRoute(path) => echoed(&path, ECHO, Refusal::unknown_route),
            Self::WrongMethod { method, .. } => echoed(&method, ECHO, Refusal::wrong_method),
            Self::TooLarge(bound) => echoed(&bound.to_string(), ECHO, Refusal::too_large),
            Self::Malformed(said) => echoed(&said, SAID, Refusal::malformed),
            Self::UnknownSpace(space) => echoed(&space, ECHO, Refusal::unknown_space),
            Self::NotBuilt(stop) => echoed(&stop, SAID, Refusal::not_built),
            Self::Unavailable => Refusal::unavailable(),
            Self::Busy(_) => Refusal::busy(),
            Self::Fault => Refusal::internal_error(),
            Self::Plane { refusal, rule } => return (*refusal, rule),
        };
        (refusal, None)
    }
}

impl Refused {
    /// Returns the refusal of a call the identity seam found no principal for, where its route
    /// needs one: a principal stated wrong in development is the call's form, as `malformed`.
    pub(crate) fn unidentified(unidentified: Unidentified) -> Self {
        match unidentified {
            Unidentified::Unauthenticated => Self::Unauthenticated,
            Unidentified::Unstated(said) => Self::Malformed(said),
            Unidentified::Refused(check) => Self::Token(check),
            Unidentified::Unavailable(issuer) => Self::Keys(issuer),
        }
    }
}

impl From<Failed> for Refused {
    /// Returns what the server answers a call the machine took to no answer.
    fn from(failed: Failed) -> Self {
        match failed {
            Failed::NotBuilt(stop)
            | Failed::Refuses(Refuses {
                words: stop,
                worded: Worded::NotBuilt,
                ..
            }) => Self::NotBuilt(stop),
            Failed::Refuses(Refuses {
                words,
                worded: Worded::Malformed,
                ..
            }) => Self::Malformed(words),
            Failed::Refuses(Refuses {
                worded: Worded::Refused(refusal),
                ..
            }) => Self::Plane {
                refusal,
                rule: None,
            },
            Failed::Store(error) if error.code() == "unavailable" => Self::Unavailable,
            Failed::Store(error) if error.code() == "not_built" => {
                Self::NotBuilt(error.to_string())
            }
            Failed::PutBack(_) | Failed::Unsure(_) => Self::Unavailable,
            Failed::Fault(_) | Failed::Store(_) => Self::Fault,
        }
    }
}

/// Returns the refusal `made` makes of `text`, cut to `most` characters; `internal_error` where
/// the text is empty, which no path, method, space, count or word of a reader or the plane is.
fn echoed(text: &str, most: usize, made: fn(&Text) -> Refusal) -> Refusal {
    Text::new(&cut(text, most)).map_or_else(|_| Refusal::internal_error(), |text| made(&text))
}
