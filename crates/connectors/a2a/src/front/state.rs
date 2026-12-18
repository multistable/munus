// SPDX-License-Identifier: Apache-2.0
//! The front's one file: for each munus task it sent on, the agent's task and context, or how the
//! agent settled its message at once, an answer or a refusal, until munus takes that end; for each
//! munus thread, the agent's own context, so that a conversation stays one at the agent and two
//! senders who use one name never share one. It is written whole to a draft beside it and renamed
//! over it, before the front first waits on the agent, so that a crash leaves the file before or
//! after a change, never between. It holds no credential.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wire::{Refusal, Text};

/// What the file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kept {
    /// For each munus task sent on, by its id, the agent's task; and each the agent kept no task of
    /// whose end munus did not take.
    pub(crate) tasks: BTreeMap<String, Sent>,
    /// For each munus thread, by its id, the agent's context.
    pub(crate) threads: BTreeMap<String, String>,
}

/// A munus task as the agent knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sent {
    /// The agent's task; none where the agent kept none, having answered or refused the munus task's
    /// message at once, and munus has not taken that end: a later carry makes it, and never sends
    /// the task on.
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
    /// How the agent settled the munus task's message at once, keeping no task: the end a later
    /// carry makes. None where the agent has a task, or where munus refused what it said for good,
    /// which leaves the refusal `failed`, with no word.
    pub(crate) settled: Option<Settled>,
}

/// How the agent settled a munus task's message at once, keeping no task of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Settled {
    /// It answered in a message: what the answer says.
    Answered(Value),
    /// It refused the message for good, or answered it in no way the front takes: the words the
    /// task's refusal, `failed`, says to its sender.
    Refused(String),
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
