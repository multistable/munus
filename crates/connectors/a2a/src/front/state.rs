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
use wire::{Refusal, Text};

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
    /// The turn the munus task was pulled in last, which the front's messages on it name.
    pub(crate) turn: String,
    /// The munus task's joined messages already handled, by id: each sent on to the agent once,
    /// refused by it for good, or the front's own, never sent.
    pub(crate) relayed: Vec<String>,
    /// What tells the agent's words last put to the sender from others of its, so that they are
    /// put once.
    pub(crate) put: Option<String>,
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
    /// file. The change stands for this start where the file could not be written: only a later
    /// start goes without it.
    ///
    /// # Errors
    ///
    /// What the file system says.
    pub(crate) fn change(&self, change: impl FnOnce(&mut Kept)) -> Result<(), String> {
        let mut kept =
            (self.kept.lock()).map_err(|_| "the state's lock was poisoned".to_owned())?;
        change(&mut kept);
        let text = serde_json::to_vec(&*kept).map_err(|said| said.to_string())?;
        let draft = self.path.with_extension("draft");
        let written = std::fs::File::create(&draft)
            .and_then(|mut file| file.write_all(&text).and_then(|()| file.sync_all()))
            .and_then(|()| std::fs::rename(&draft, &self.path));
        written.map_err(|error| format!("the state file could not be written: {error}"))
    }
}

/// Returns the refusal of a start whose state file at `path` holds another thing, or cannot be read
/// or written.
pub(super) fn unusable(path: &Path) -> Refusal {
    let takes = "the path of a file that a front wrote, or where this user can write one";
    let named = (
        Text::new("state"),
        Text::new(&path.to_string_lossy()),
        Text::new(takes),
    );
    let (Ok(option), Ok(value), Ok(takes)) = named else {
        return Refusal::data_unusable();
    };
    Refusal::invalid_value(&option, &value, &takes)
}

#[cfg(test)]
mod tests {
    use super::{Sent, State};

    /// A change that could not be written stands for the start that made it, so that a disk with
    /// no room costs no task its carry; a later start reads the file as it was.
    ///
    /// Scenario: a state in a folder of the test's own; `t1` kept; the folder removed, then `t2`
    /// kept.
    ///
    /// Expected behavior:
    /// - the first is written and read back; the second says the file could not be written, and
    ///   the state holds both.
    #[test]
    fn a_change_that_could_not_be_written_stands_for_its_start() {
        let folder = std::env::temp_dir().join(format!("munus-front-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("front.state");
        let state = State::open(&path).unwrap();
        let keep = |task: &str| {
            let task = task.to_owned();
            state.change(|kept| {
                kept.tasks.insert(task, Sent::default());
            })
        };

        let written = keep("t1");
        let read = State::open(&path).unwrap().kept();
        std::fs::remove_dir_all(&folder).unwrap();
        let unwritten = keep("t2");

        assert_eq!(written, Ok(()));
        assert_eq!(read.tasks.keys().collect::<Vec<_>>(), ["t1"]);
        assert!(
            unwritten.is_err_and(|said| said.contains("could not be written")),
            "the second change was written"
        );
        assert_eq!(state.kept().tasks.len(), 2);
    }
}
