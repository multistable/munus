// SPDX-License-Identifier: Apache-2.0
//! What the log says failed: where, of what kind, the program's own words, and how often.

use serde_json::{Map, Value, json};

/// What failed, in a space, as an event of the log says it: the space, the kind of failure, the
/// program's own words of it, and how many times it came again since the log last said it.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Failed, Failure};
///
/// let failed = Failed { space: "dev".to_owned(), kind: Failure::Store, note: "unavailable".to_owned(), repeated: 0 };
/// assert_eq!(Event::CallFailed(failed).value()["note"], "unavailable");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    /// The space it failed in.
    pub space: String,
    /// What failed.
    pub kind: Failure,
    /// The program's own words of what failed: ids, counts and states, never a message's content.
    pub note: String,
    /// How many times the same failure came again since the log last said it: `0` on the line
    /// that says it first, which carries no `repeated`.
    pub repeated: u64,
}

impl Failed {
    /// Writes its fields into `value`, in their order: where it failed under `at`, `space` or a
    /// front's `seat`, then the kind, the note, and how many times it came again, where it did.
    pub(super) fn fields(&self, at: &str, value: &mut Map<String, Value>) {
        value.insert(at.to_owned(), json!(self.space));
        value.insert("kind".to_owned(), json!(self.kind.name()));
        value.insert("note".to_owned(), json!(self.note));
        if self.repeated > 0 {
            value.insert("repeated".to_owned(), json!(self.repeated.to_string()));
        }
    }
}

/// What failed in a loop's call or a call on a space, as the machine says it.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Failure::NotBuilt.name(), "not_built");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The call met what the machine has not built.
    NotBuilt,
    /// The call met a fault.
    Fault,
    /// The store did not answer.
    Store,
    /// The call cannot say whether its commit was made.
    Unsure,
    /// What the call would have sent was refused before it left.
    Refused,
}

impl Failure {
    /// Returns the failure's name, as an event says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotBuilt => "not_built",
            Self::Fault => "fault",
            Self::Store => "store",
            Self::Unsure => "unsure",
            Self::Refused => "refused",
        }
    }
}
