// SPDX-License-Identifier: Apache-2.0
//! What the log says of what its server's ledger took: `act.landed`, a line for each entry once it
//! is kept, naming the task it is on, and `task.ended`, one for each task that an entry ended,
//! each naming its space. Each
//! holds words of the wire, roles, ids the plane made and counts: never a seat's key, a principal's
//! name, a text or a field's value. An act's id is its caller's to choose, so its digest stands for
//! it; an id the plane derived is made of a principal's name among others, so it is not given.

use serde_json::{Map, Value, json};
use wire::{ActName, Content, Detail, Digest, Ending};

/// What `act.landed` says: an act, or a reaction of the plane, that the ledger holds.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{ActLanded, Event};
/// use wire::{ActName, Content};
///
/// let landed = ActLanded {
///     space: "dev".to_owned(),
///     act: ActName::Send,
///     id: Some(Content::new("a1".into()).digest()?),
///     revision: 4,
///     made_as: Some("agent".to_owned()),
///     task: Some("task-1".to_owned()),
///     to: vec!["agent".to_owned()],
///     opened: vec!["task-1".to_owned()],
/// };
/// let value = Event::ActLanded(landed).value();
/// let said = (value["act"].as_str(), value["as"].as_str(), value["task"].as_str());
/// assert_eq!(said, (Some("send"), Some("agent"), Some("task-1")));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActLanded {
    /// The space whose ledger took it.
    pub space: String,
    /// The act's word, as the wire spells it.
    pub act: ActName,
    /// The digest of its id, as of a content that is the id's text: a caller chose the id, so it
    /// is never written as given, and whoever holds it can find its line. None where the plane
    /// derived the id, whose line carries no `id`: its revision names it.
    pub id: Option<Digest<Content>>,
    /// Its revision, its place in the ledger.
    pub revision: u64,
    /// The role of the seat it was made as, `owner` for the space's owner; none for the plane's.
    pub made_as: Option<String>,
    /// The task it is on, as the plane names it, where it is on one; none where it is on none, as
    /// a rule or a take of a seat, or on several, as a send of copies or a cancel that ends several
    /// of them, whose line carries no `task`: `opened` and the lines of `task.ended` name those.
    pub task: Option<String>,
    /// The role of each address a send is to, in the order it names them; none for another act,
    /// whose line carries no `to`.
    pub to: Vec<String>,
    /// The ids of what it opened or holds, as its receipt names them; where none, its line
    /// carries no `opened`.
    pub opened: Vec<String>,
}

impl ActLanded {
    /// Writes its fields into `value`, in their order, the id, the task and each list only where it
    /// holds something and the revision, a whole number of 64 bits, as text.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("space".to_owned(), json!(self.space));
        value.insert("act".to_owned(), json!(self.act));
        if let Some(id) = &self.id {
            value.insert("id".to_owned(), json!(id.as_str()));
        }
        value.insert("revision".to_owned(), json!(self.revision.to_string()));
        if let Some(role) = &self.made_as {
            value.insert("as".to_owned(), json!(role));
        }
        if let Some(task) = &self.task {
            value.insert("task".to_owned(), json!(task));
        }
        for (key, each) in [("to", &self.to), ("opened", &self.opened)] {
            if !each.is_empty() {
                value.insert(key.to_owned(), json!(each));
            }
        }
    }
}

/// What `task.ended` says: a task that an entry of the ledger ended.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, TaskEnded};
/// use wire::{Detail, Ending};
///
/// let ended = TaskEnded {
///     space: "dev".to_owned(),
///     task: "task-1".to_owned(),
///     ending: Ending::Completed,
///     detail: Some(Detail::Answer),
///     revision: 7,
///     seconds: 90,
/// };
/// let value = Event::TaskEnded(ended).value();
/// assert_eq!((value["ending"].as_str(), value["seconds"].as_str()), (Some("completed"), Some("90")));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskEnded {
    /// The space whose ledger ended it.
    pub space: String,
    /// The task.
    pub task: String,
    /// How it ended.
    pub ending: Ending,
    /// The ending's detail; where it has none, its line carries no `detail`.
    pub detail: Option<Detail>,
    /// The revision of the entry that ended it.
    pub revision: u64,
    /// How many seconds it was open, from its start to its end.
    pub seconds: u64,
}

impl TaskEnded {
    /// Writes its fields into `value`, in their order, the detail only where it has one and each
    /// whole number of 64 bits as text.
    pub(super) fn fields(&self, value: &mut Map<String, Value>) {
        value.insert("space".to_owned(), json!(self.space));
        value.insert("task".to_owned(), json!(self.task));
        value.insert("ending".to_owned(), json!(self.ending));
        if let Some(detail) = self.detail {
            value.insert("detail".to_owned(), json!(detail));
        }
        value.insert("revision".to_owned(), json!(self.revision.to_string()));
        value.insert("seconds".to_owned(), json!(self.seconds.to_string()));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::json;
    use wire::{ActName, Content, Detail, Ending};

    use super::{ActLanded, TaskEnded};
    use crate::serve::Event;

    /// Returns ana's send in `dev` under the id `a1`, which opened `task-1` and is on it, at the
    /// revision 4.
    pub fn landed() -> ActLanded {
        ActLanded {
            space: "dev".to_owned(),
            act: ActName::Send,
            id: Some(Content::new(json!("a1")).digest().unwrap()),
            revision: 4,
            made_as: Some("agent".to_owned()),
            task: Some("task-1".to_owned()),
            to: vec!["agent".to_owned()],
            opened: vec!["task-1".to_owned()],
        }
    }

    /// Returns the ending of `task-1` in `dev` by its answer, at the revision 7.
    pub fn ended() -> TaskEnded {
        TaskEnded {
            space: "dev".to_owned(),
            task: "task-1".to_owned(),
            ending: Ending::Completed,
            detail: Some(Detail::Answer),
            revision: 7,
            seconds: 90,
        }
    }

    /// An act's line and a task's say each field in its place, its space first, a digest in place
    /// of the act's id, each count as a string, and leave out what there is none of.
    ///
    /// Scenario: ana's send in `dev` under the id `a1`, at the revision 4, which opened `task-1` and
    /// is on it; the plane's `end` at the revision 18446744073709551615, which has no id, no seat,
    /// no task, no address and opened nothing; `task-1` completed by its answer at the revision 7 after 90 seconds; and
    /// a task that expired, an ending with no detail.
    ///
    /// Expected behavior:
    /// - the four lines are asserted whole: the send's says its `task` after its `as`, the plane's
    ///   carries no `id`, no `as`, no `task`, no `to` and no `opened`, and the expired task's no
    ///   `detail`;
    /// - the id is the digest `printf '{"content":"a1"}' | shasum -a 256` prints.
    #[test]
    fn an_act_s_line_and_a_task_s_say_each_field_and_leave_out_what_there_is_none_of() {
        let plane = ActLanded {
            act: ActName::End,
            id: None,
            revision: u64::MAX,
            made_as: None,
            task: None,
            to: Vec::new(),
            opened: Vec::new(),
            ..landed()
        };
        let expired = TaskEnded {
            ending: Ending::Expired,
            detail: None,
            ..ended()
        };

        let lines = [
            Event::ActLanded(landed()).line().unwrap(),
            Event::ActLanded(plane).line().unwrap(),
            Event::TaskEnded(ended()).line().unwrap(),
            Event::TaskEnded(expired).line().unwrap(),
        ];

        assert_eq!(
            lines,
            [
                r#"{"event":"act.landed","level":"info","space":"dev","act":"send","id":"sha256:ef8a75d4faa59bdc4ca778d450fcedbe197ecbd6d80726b65f650087644aded4","revision":"4","as":"agent","task":"task-1","to":["agent"],"opened":["task-1"]}"#,
                r#"{"event":"act.landed","level":"info","space":"dev","act":"end","revision":"18446744073709551615"}"#,
                r#"{"event":"task.ended","level":"info","space":"dev","task":"task-1","ending":"completed","detail":"answer","revision":"7","seconds":"90"}"#,
                r#"{"event":"task.ended","level":"info","space":"dev","task":"task-1","ending":"expired","revision":"7","seconds":"90"}"#,
            ]
        );
    }
}
