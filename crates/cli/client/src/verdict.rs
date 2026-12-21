// SPDX-License-Identifier: Apache-2.0
//! The verdict on an act whose call failed, sure or unsure, over every attempt made of it: the crate's table, as code.
//!
//! Two questions decide it: whether an attempt so far may have landed, which
//! each failure answers for its own attempt and never takes back, and whether
//! the answer that ended the call speaks about the act's id.

use wire::{Code, Open, Problem, Reason};

use crate::failure::{Class, Failure, Transport};
use crate::retry::Retry;

/// The status of a stop as not built, which keeps nothing and meets the same stop when sent again.
const NOT_BUILT: u16 = 501;

/// The status of a head past a server's bound, which it answers before any route reads the call,
/// whatever its body: hyper's own answer has none, and a proxy's may hold anything.
const HEAD_TOO_LARGE: u16 = 431;

/// Whether an act may have been recorded, by what the attempts made of it so far were answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Landed {
    /// No attempt may have landed: each never reached the server, or was refused before anything was kept.
    No,
    /// An attempt may have landed.
    Maybe,
}

impl Landed {
    /// Returns whether the act may have been recorded once another attempt of it failed as `class`.
    pub(crate) fn after(self, class: &Class) -> Self {
        match class {
            Class::Refused(problem) if undecided(problem) => Self::Maybe,
            Class::NotTheShape { status, .. } if *status == HEAD_TOO_LARGE => self,
            Class::Transport(Transport::Dropped | Transport::Late) | Class::NotTheShape { .. } => {
                Self::Maybe
            }
            Class::Refused(_)
            | Class::Unauthenticated
            | Class::Transport(
                Transport::Unsent
                | Transport::Unreached
                | Transport::Refused
                | Transport::Nowhere
                | Transport::Unconnected
                | Transport::Untrusted { .. },
            )
            | Class::Withheld(_) => self,
        }
    }

    /// Returns `failure`, saying that an attempt of its call may have landed where one may have.
    fn told(self, failure: Failure) -> Failure {
        match self {
            Self::Maybe => failure.maybe_landed(),
            Self::No => failure,
        }
    }

    /// Says whether an act whose call ended as `class` is unsure, where `self` is over every attempt, the last included.
    pub(crate) fn unsure(self, class: &Class) -> bool {
        match class {
            Class::Refused(problem) if of_the_id(problem) => false,
            Class::NotTheShape { status, .. } if *status == HEAD_TOO_LARGE => self == Self::Maybe,
            Class::Refused(_)
            | Class::Unauthenticated
            | Class::Transport(Transport::Untrusted { .. })
            | Class::Withheld(_) => self == Self::Maybe,
            Class::Transport(_) | Class::NotTheShape { .. } => true,
        }
    }
}

/// How a call with no answer ended: the failure that ended it, and what is known of an act it carried over every attempt, the last included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ended {
    /// The failure that ended the call.
    pub(crate) class: Class,
    /// Whether an attempt may have landed.
    pub(crate) landed: Landed,
}

impl Ended {
    /// Returns the failure of the act that `retry` holds, whose call ended so: with that retry where the act is left unsure, and without one where it is sure.
    pub(crate) fn of_act(self, retry: &Retry) -> Failure {
        if self.landed.unsure(&self.class) {
            self.landed.told(Failure::unsure(self.class, retry))
        } else {
            Failure::of(self.class)
        }
    }

    /// Returns the failure of a call that is no act, whose call ended so: no retry, and whether an
    /// attempt of it may have landed.
    pub(crate) fn of_call(self) -> Failure {
        self.landed.told(Failure::of(self.class))
    }
}

/// Says whether `problem` leaves open what became of the attempt it answers: its code says that the server could not finish, or its status that the server failed, in a way other than a stop as not built.
fn undecided(problem: &Problem) -> bool {
    problem.refusal().code() == Code::Transient
        || (problem.status() >= 500 && problem.status() != NOT_BUILT)
}

/// Says whether `problem` is the plane's word about the act's own id: another act is recorded under it, so this one is not, and no attempt of it can be (§9, clause 3).
fn of_the_id(problem: &Problem) -> bool {
    problem.status() < 500 && problem.refusal().reason() == &Open::Known(Reason::IdConflict)
}

#[cfg(test)]
mod tests {
    use wire::{Problem, Refusal, Text};

    use super::Landed;
    use crate::failure::{Class, Distrust, Transport, Withheld};

    /// The problem of an id under which another act is recorded, answered with `status`.
    fn conflict(status: u16) -> Class {
        let line = format!(
            r#"{{"type":"id_conflict","status":{status},"title":"Another act.","code":"refused","reason":"id_conflict","details":{{}},"fix":"Make another id."}}"#
        );
        Class::Refused(Box::new(serde_json::from_str(&line).unwrap()))
    }

    /// The problem that `refusal` is, answered with `status`.
    fn refused(refusal: Refusal, status: u16) -> Class {
        Class::Refused(Box::new(Problem::new(refusal, status, None).unwrap()))
    }

    /// The verdict on an act is the crate's table, row by row.
    ///
    /// Scenario: each failure that ends an act's call, where no attempt before it may have landed,
    /// then where one may have (§9, clause 3): a conflict of the id, under 409 and under 500; 401;
    /// other problems of 400, 404, 409 and 501; a problem of 500 and one of 503; one whose code is
    /// `transient` under 429; an answer that is not the shape, and a 431 that is no problem; each
    /// reason that no whole answer came; a retry withheld from another principal; a call withheld
    /// as it would go in clear; and a server over `https` not trusted, for its certificate and for
    /// its handshake.
    ///
    /// Expected behavior:
    /// - a conflict under 409 leaves the act sure in both;
    /// - 401, the other problems of 400 to 499, 501, a 431 that is no problem, what the client
    ///   withheld and a server not trusted leave it sure where none before may have landed, and
    ///   unsure where one may have;
    /// - every other leaves it unsure in both.
    #[test]
    fn the_verdict_on_an_act_is_the_crate_s_table_row_by_row() {
        let name = Text::new("dev").unwrap();
        let table = [
            (conflict(409), [false, false]),
            (Class::Unauthenticated, [false, true]),
            (refused(Refusal::invalid_usage(&name), 400), [false, true]),
            (refused(Refusal::unknown_name(&name), 404), [false, true]),
            (refused(Refusal::pair(), 409), [false, true]),
            (refused(Refusal::internal_error(), 501), [false, true]),
            (Class::Withheld(Withheld::AnotherPrincipal), [false, true]),
            (Class::Withheld(Withheld::InClear), [false, true]),
            (
                Class::NotTheShape {
                    status: 431,
                    said: "a problem was expected".to_owned(),
                },
                [false, true],
            ),
            (
                Class::Transport(Transport::Untrusted {
                    cause: Distrust::Certificate,
                }),
                [false, true],
            ),
            (
                Class::Transport(Transport::Untrusted {
                    cause: Distrust::Handshake,
                }),
                [false, true],
            ),
            (conflict(500), [true, true]),
            (refused(Refusal::internal_error(), 500), [true, true]),
            (refused(Refusal::internal_error(), 503), [true, true]),
            (refused(Refusal::timed_out(), 429), [true, true]),
            (
                Class::NotTheShape {
                    status: 200,
                    said: "the receipt is of another act".to_owned(),
                },
                [true, true],
            ),
            (Class::Transport(Transport::Unsent), [true, true]),
            (Class::Transport(Transport::Unreached), [true, true]),
            (Class::Transport(Transport::Refused), [true, true]),
            (Class::Transport(Transport::Dropped), [true, true]),
            (Class::Transport(Transport::Late), [true, true]),
        ];
        for (class, unsure) in table {
            let verdicts =
                [Landed::No, Landed::Maybe].map(|before| before.after(&class).unsure(&class));
            assert_eq!(verdicts, unsure, "{class:?}");
        }
    }
}
