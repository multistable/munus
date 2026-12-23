// SPDX-License-Identifier: Apache-2.0
//! What the log says of an act its server's plane refused: `act.refused`, one line for each,
//! naming its space, its word, the digest of its id, the role it was made as, and the code, the
//! reason and who can clear it, as the refusal its caller was answered says them. It holds no
//! word the caller chose: never the id as given, a seat's key, a text or the refusal's details.
//! An act that is not read as one, a signal and a read have no line.

use serde_json::{Map, Value, json};
use wire::{ActName, Content, Digest, Reason};

/// What `act.refused` says: an act the plane refused, its caller answered.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{ActRefused, Event};
/// use wire::{ActName, Content, Reason};
///
/// let refused = ActRefused {
///     space: "dev".to_owned(),
///     act: ActName::Send,
///     id: Content::new("a1".into()).digest()?,
///     made_as: "agent".to_owned(),
///     reason: Reason::NotEligible,
/// };
/// let value = Event::ActRefused(refused).value();
/// let said = (value["reason"].as_str(), value["answers"].as_str());
/// assert_eq!(said, (Some("not_eligible"), Some("owner")));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActRefused {
    /// The space whose plane refused it.
    pub space: String,
    /// The act's word, as the wire spells it.
    pub act: ActName,
    /// The digest of its id, as of a content that is the id's text: its caller chose the id, so
    /// it is never written as given, and whoever holds it can find its line.
    pub id: Digest<Content>,
    /// The role of the seat it was made as, `owner` for the space's owner.
    pub made_as: String,
    /// The reason it was refused for, whose code and whose member of who can clear it the line
    /// says too, as the refusal does.
    pub reason: Reason,
}

impl ActRefused {
    /// Writes its fields into `value`, in their order: the space, the act, the id, `as`, then the
    /// refusal's `code`, `reason` and `answers`.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("space".to_owned(), json!(self.space));
        value.insert("act".to_owned(), json!(self.act));
        value.insert("id".to_owned(), json!(self.id.as_str()));
        value.insert("as".to_owned(), json!(self.made_as));
        value.insert("code".to_owned(), json!(self.reason.code().name()));
        value.insert("reason".to_owned(), json!(self.reason.name()));
        let answers = self.reason.answers();
        value.insert("answers".to_owned(), json!(answers.name()));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::json;
    use wire::{ActName, Content, Reason};

    use super::ActRefused;
    use crate::serve::Event;

    /// Returns ana's send in `dev` under the id `a1`, made as `agent`, refused `not_eligible`.
    pub fn refused() -> ActRefused {
        ActRefused {
            space: "dev".to_owned(),
            act: ActName::Send,
            id: Content::new(json!("a1")).digest().unwrap(),
            made_as: "agent".to_owned(),
            reason: Reason::NotEligible,
        }
    }

    /// A refused act's line says each field in its place, its space first, a digest in place of
    /// the act's id, and the refusal's code, reason and who can clear it, as the refusal says them.
    ///
    /// Scenario: ana's send in `dev` under the id `a1`, made as `agent`, refused `not_eligible`;
    /// and the owner's `rule` under the same id, refused `chartered`.
    ///
    /// Expected behavior:
    /// - the two lines are asserted whole: the send's code is `refused` and its refusal is the
    ///   owner's to clear, the rule's code is `refused` and its refusal the operator's;
    /// - the id is the digest `printf '{"content":"a1"}' | shasum -a 256` prints.
    #[test]
    fn a_refused_act_s_line_says_each_field_and_the_refusal_s_code_reason_and_answers() {
        let chartered = ActRefused {
            act: ActName::Rule,
            made_as: "owner".to_owned(),
            reason: Reason::Chartered,
            ..refused()
        };

        let lines = [
            Event::ActRefused(refused()).line().unwrap(),
            Event::ActRefused(chartered).line().unwrap(),
        ];

        assert_eq!(
            lines,
            [
                r#"{"event":"act.refused","level":"info","space":"dev","act":"send","id":"sha256:ef8a75d4faa59bdc4ca778d450fcedbe197ecbd6d80726b65f650087644aded4","as":"agent","code":"refused","reason":"not_eligible","answers":"owner"}"#,
                r#"{"event":"act.refused","level":"info","space":"dev","act":"rule","id":"sha256:ef8a75d4faa59bdc4ca778d450fcedbe197ecbd6d80726b65f650087644aded4","as":"owner","code":"refused","reason":"chartered","answers":"operator"}"#,
            ]
        );
    }
}
