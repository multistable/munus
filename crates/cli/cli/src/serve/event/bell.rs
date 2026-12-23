// SPDX-License-Identifier: Apache-2.0
//! What the log says of a bell that got no reply (§8.4, rules 2 and 9): `bell.unanswered`, one
//! line for each, naming the door by its registration, the task and the attempt, why no reply
//! came, and when its key is tried again. Its ids are those the plane made, a registration's and a
//! task's, as `act.landed` and `task.ended` name them: never the door's URL, the seat's key, the
//! hand's id, which is made of a principal's name, or the token.

use serde_json::{Map, Value, json};

/// What `bell.unanswered` says: a bell that left, or was due to leave, and got no reply.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{BellUnanswered, Event, NoReply};
///
/// let unanswered = BellUnanswered {
///     space: "dev".to_owned(),
///     registration: "hold-3".to_owned(),
///     task: "task-41".to_owned(),
///     attempt: 1,
///     why: NoReply::TimedOut,
///     next: 1_800_000_090,
/// };
/// let value = Event::BellUnanswered(unanswered).value();
/// assert_eq!((value["why"].as_str(), value["next"].as_str()), (Some("timed_out"), Some("1800000090")));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BellUnanswered {
    /// The space whose door it was.
    pub space: String,
    /// The registration whose door it was rung at, by its id: what `munus read door` names.
    pub registration: String,
    /// The task it handed, by its id.
    pub task: String,
    /// The attempt it belongs to, counted at its key since the last reply (§8.4, rule 4).
    pub attempt: u32,
    /// Why no reply came.
    pub why: NoReply,
    /// When its key's next attempt falls due, in seconds of the store's time since 1970, as a
    /// bell's `counts_until` is: a minute after its wait runs out, doubling with each attempt, to
    /// an hour (§8.4, rule 9); unless an act takes or ends the task first.
    pub next: u64,
}

impl BellUnanswered {
    /// Writes its fields into `value`, in their order: the space, the registration, the task, the
    /// attempt, why, the status where why is one, and when the key is next tried; each whole
    /// number as text, as the wire writes one.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("space".to_owned(), json!(self.space));
        value.insert("registration".to_owned(), json!(self.registration));
        value.insert("task".to_owned(), json!(self.task));
        value.insert("attempt".to_owned(), json!(self.attempt.to_string()));
        value.insert("why".to_owned(), json!(self.why.name()));
        if let NoReply::Status(status) = self.why {
            value.insert("status".to_owned(), json!(status.to_string()));
        }
        value.insert("next".to_owned(), json!(self.next.to_string()));
    }
}

/// Why a bell got no reply: what the door's port says of an answer that is none, or what the
/// machine says of a bell it did not ring in time or could not read, each by the code's own word.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::NoReply::Status(503).name(), "status");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoReply {
    /// The door answered with this status, not 200, a redirect among them.
    Status(u16),
    /// No whole answer came within the hand's wait.
    TimedOut,
    /// No connection was made.
    Unreached,
    /// The answer's body was past the cap.
    TooLarge,
    /// The connection broke, or what came back was no HTTP answer.
    Broken,
    /// The door answered with status 200, and its body is no reply.
    Garbled,
    /// The hand's time had passed by the store's clock before it was rung, so it was not.
    Late,
}

impl NoReply {
    /// Returns its word, as the line says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Status(_) => "status",
            Self::TimedOut => "timed_out",
            Self::Unreached => "unreached",
            Self::TooLarge => "too_large",
            Self::Broken => "broken",
            Self::Garbled => "garbled",
            Self::Late => "late",
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{BellUnanswered, NoReply};
    use crate::serve::Event;

    /// Returns a bell of the task `task-41` at the door of `hold-3` in `dev`, its first attempt
    /// timed out, its key tried again at 1800000090.
    pub fn unanswered() -> BellUnanswered {
        BellUnanswered {
            space: "dev".to_owned(),
            registration: "hold-3".to_owned(),
            task: "task-41".to_owned(),
            attempt: 1,
            why: NoReply::TimedOut,
            next: 1_800_000_090,
        }
    }

    /// A bell with no reply is one line of ids, counts and words: its first attempt, and its
    /// twentieth, which says the status the door answered.
    ///
    /// Scenario: the bell of `task-41` at the door of `hold-3` in `dev` timed out at its first
    /// attempt, its key tried again a minute after its wait; its twentieth was answered 503, its
    /// key tried again an hour after its wait, which ran out at 1800046800.
    ///
    /// Expected behavior:
    /// - the first line is asserted whole, with no `status`;
    /// - the twentieth line is asserted whole, `status` after `why`, every number as text.
    #[test]
    fn a_bell_with_no_reply_is_one_line_of_ids_counts_and_words() {
        let first = unanswered();
        let twentieth = BellUnanswered {
            attempt: 20,
            why: NoReply::Status(503),
            next: 1_800_050_400,
            ..unanswered()
        };

        let lines = [
            Event::BellUnanswered(first).line().unwrap(),
            Event::BellUnanswered(twentieth).line().unwrap(),
        ];

        assert_eq!(
            lines,
            [
                r#"{"event":"bell.unanswered","level":"info","space":"dev","registration":"hold-3","task":"task-41","attempt":"1","why":"timed_out","next":"1800000090"}"#,
                r#"{"event":"bell.unanswered","level":"info","space":"dev","registration":"hold-3","task":"task-41","attempt":"20","why":"status","status":"503","next":"1800050400"}"#,
            ]
        );
    }

    /// Each reason a bell got no reply has its own word, the code's own.
    ///
    /// Scenario: every member of the sum, a status among them.
    ///
    /// Expected behavior:
    /// - the words are `status`, `timed_out`, `unreached`, `too_large`, `broken`, `garbled` and
    ///   `late`, in the order of the sum.
    #[test]
    fn each_reason_a_bell_got_no_reply_has_its_own_word() {
        let each = [
            NoReply::Status(500),
            NoReply::TimedOut,
            NoReply::Unreached,
            NoReply::TooLarge,
            NoReply::Broken,
            NoReply::Garbled,
            NoReply::Late,
        ];

        let words: Vec<&str> = each.into_iter().map(NoReply::name).collect();

        assert_eq!(
            words,
            [
                "status",
                "timed_out",
                "unreached",
                "too_large",
                "broken",
                "garbled",
                "late"
            ]
        );
    }
}
