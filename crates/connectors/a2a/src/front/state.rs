// SPDX-License-Identifier: Apache-2.0
//! The front's one file: for each munus task it sent on, the agent's task and context; for each
//! munus thread, the agent's own context, so that a conversation stays one at the agent and two
//! senders who use one name never share one. It is written whole to a draft beside it and renamed
//! over it, before the front first waits on the agent, so that a crash leaves the file before or
//! after a change, never between. It holds no credential.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// What the file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kept {
    /// For each munus task sent on, by its id, the agent's task.
    pub(crate) tasks: BTreeMap<String, Sent>,
    /// For each munus thread, by its id, the agent's context.
    pub(crate) threads: BTreeMap<String, String>,
}

/// A munus task as the agent knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sent {
    /// The agent's task.
    pub(crate) task: String,
    /// The agent's context.
    pub(crate) context: String,
    /// How many questions the front has put on the munus task for the agent, so that each act
    /// it makes there has an id of its own.
    #[serde(default)]
    pub(crate) asked: usize,
    /// The munus task's joined messages already handled, by id: each sent on to the agent once,
    /// or the front's own, never sent.
    #[serde(default)]
    pub(crate) relayed: Vec<String>,
    /// The id of the agent's message last put to the sender as a question, so that it is put
    /// once.
    #[serde(default)]
    pub(crate) question: Option<String>,
}

/// Whether the front still holds a task, or gave it back to munus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holding {
    /// It holds it still.
    Held,
    /// It gave it back: the task is no longer the front's.
    GivenBack,
}

impl Kept {
    /// Keeps `sent` for `task` as sent on to the agent, where the front did not give it back
    /// meanwhile (`given`): a task given back is no longer the front's, and is not kept again.
    pub(crate) fn sent_on(&mut self, task: &str, sent: Sent, holding: Holding) {
        if holding == Holding::Held {
            self.tasks.insert(task.to_owned(), sent);
        }
    }

    /// Keeps `sent` for `task` in place of what it held, where it holds `task` still and the front
    /// did not give it back meanwhile (`holding`): a carry still running never writes back a task
    /// given back or forgotten.
    pub(crate) fn kept_on(&mut self, task: &str, sent: Sent, holding: Holding) {
        if let Some(entry) = self
            .tasks
            .get_mut(task)
            .filter(|_| holding == Holding::Held)
        {
            *entry = sent;
        }
    }
}

/// The file and what it holds, changed by one writer at a time.
pub(crate) struct State {
    /// Where it is.
    path: PathBuf,
    /// What it holds.
    kept: Mutex<Kept>,
}

impl State {
    /// Returns the state at `path`: what it holds, or nothing where there is no file.
    ///
    /// # Errors
    ///
    /// What the file system says, and a file that is not the state's shape.
    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        let kept = match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|said| format!("the state file is not the front's: {said}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Kept::default(),
            Err(error) => return Err(format!("the state file could not be read: {error}")),
        };
        Ok(Self {
            path: path.to_owned(),
            kept: Mutex::new(kept),
        })
    }

    /// Returns what it holds now.
    pub(crate) fn kept(&self) -> Kept {
        self.kept.lock().map_or_default(|kept| kept.clone())
    }

    /// Changes what it holds by `change`, and writes it whole: to a draft, then renamed over the
    /// file.
    ///
    /// # Errors
    ///
    /// What the file system says.
    pub(crate) fn change(&self, change: impl FnOnce(&mut Kept)) -> Result<(), String> {
        let mut kept =
            (self.kept.lock()).map_err(|_| "the state's lock was poisoned".to_owned())?;
        let mut next = kept.clone();
        change(&mut next);
        let text = serde_json::to_vec(&next).map_err(|said| said.to_string())?;
        let draft = self.path.with_extension("draft");
        let written = std::fs::File::create(&draft)
            .and_then(|mut file| file.write_all(&text).and_then(|()| file.sync_all()))
            .and_then(|()| std::fs::rename(&draft, &self.path));
        written.map_err(|error| format!("the state file could not be written: {error}"))?;
        *kept = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Holding, Kept, Sent};

    /// A carry still running never writes back a task the front gave back or forgot: a change
    /// after it is kept only for a task the file holds and the front still holds.
    ///
    /// Scenario: `t1` given back, then a carry keeps it as sent on and as changed; `t2` forgotten,
    /// then a carry keeps it as changed; `t3` held, kept as sent on, then as changed.
    ///
    /// Expected behavior:
    /// - the file holds `t3` alone, as changed last.
    #[test]
    fn a_task_given_back_or_forgotten_is_never_written_back() {
        let mut kept = Kept::default();
        let asked = Sent {
            asked: 1,
            ..Sent::default()
        };

        kept.sent_on("t1", Sent::default(), Holding::GivenBack);
        kept.kept_on("t1", asked.clone(), Holding::GivenBack);
        kept.kept_on("t2", asked.clone(), Holding::Held);
        kept.sent_on("t3", Sent::default(), Holding::Held);
        kept.kept_on("t3", asked.clone(), Holding::Held);

        assert_eq!(kept.tasks.keys().collect::<Vec<_>>(), ["t3"]);
        assert_eq!(kept.tasks.get("t3"), Some(&asked));
    }
}
