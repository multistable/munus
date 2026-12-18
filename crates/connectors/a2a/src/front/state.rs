// SPDX-License-Identifier: Apache-2.0
//! The front's one file: for each munus task it sent on, the agent's task and context, or how the
//! agent settled its message at once, an answer or a refusal, until munus takes that end; for each
//! munus thread, the agent's own context, so that a conversation stays one at the agent and two
//! senders who use one name never share one. It is written whole to a draft beside it and renamed
//! over it, before the front first waits on the agent, so that a crash leaves the file before or
//! after a change, never between. Its owner alone may read it, since it may hold what an agent said
//! to a sender. It holds no credential.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use cli::serve::{Files as _, SystemFiles};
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
    /// carry makes, kept no longer than the task is open at munus. None where the agent has a task,
    /// or where munus refused what it said for good, which leaves the refusal `failed`, with no word.
    pub(crate) settled: Option<Settled>,
}

/// How the agent settled a munus task's message at once, keeping no task of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Settled {
    /// It answered in a message: what the answer says.
    Answered(#[serde(with = "text")] Value),
    /// It refused the message for good, or answered it in no way the front takes: the words the
    /// task's refusal, `failed`, says to its sender.
    Refused(String),
}

/// An agent's answer in the file: a string that holds its JSON, so that the file is nested no deeper
/// for it. JSON is read to a depth, and an answer read just within it would make a file past it,
/// which no later start could open.
mod text {
    use serde::{Deserialize as _, Deserializer, Serializer, de};
    use serde_json::Value;

    /// Writes `answer` as the string of its JSON.
    pub(super) fn serialize<S: Serializer>(answer: &Value, into: S) -> Result<S::Ok, S::Error> {
        into.serialize_str(&answer.to_string())
    }

    /// Reads an answer back from the string of its JSON.
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Value, D::Error> {
        serde_json::from_str(&String::deserialize(from)?).map_err(de::Error::custom)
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
            Err(error) if error.kind() == io::ErrorKind::NotFound => Kept::default(),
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
        let text = serde_json::to_string(&*kept).map_err(|said| said.to_string())?;
        let draft = self.path.with_extension("draft");
        drafted(&draft, &text)
            .and_then(|()| std::fs::rename(&draft, &self.path))
            .map_err(|error| format!("the state file could not be written: {error}"))
    }
}

/// Writes `text` to a new file at `draft`, its owner's alone to read from the moment it is made, as
/// munus writes the file of its token. One left there by a start that stopped before it renamed its
/// draft is removed first, since it may be open to others.
fn drafted(draft: &Path, text: &str) -> io::Result<()> {
    match std::fs::remove_file(draft) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        Ok(()) | Err(_) => {}
    }
    let mut file = SystemFiles.make_draft(draft)?;
    SystemFiles.write(&mut file, text)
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
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::{Kept, Sent, Settled, State};

    /// A folder of one test's own, removed as the test ends.
    struct Folder(PathBuf);

    impl Folder {
        /// Makes the folder named after `word`.
        fn made(word: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("munus-front-{}-{word}", std::process::id()));
            let _removed = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        /// The path of `name` in it.
        fn at(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _removed = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Returns the change that keeps the task `t1` as settled by `answer`.
    fn answered(answer: Value) -> impl FnOnce(&mut Kept) {
        |kept| {
            let settled = Some(Settled::Answered(answer));
            let sent = Sent {
                settled,
                ..Sent::default()
            };
            kept.tasks.insert("t1".to_owned(), sent);
        }
    }

    /// Returns the permissions of the file at `path`.
    #[cfg(unix)]
    fn mode(path: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    /// The file is its owner's alone to read, since it may hold what an agent said to a sender:
    /// once made, and after each change.
    ///
    /// Scenario: a state opened where no file is, changed twice.
    ///
    /// Expected behavior:
    /// - the file's mode is `0600` after each change.
    #[cfg(unix)]
    #[test]
    fn the_file_is_its_owner_s_alone_to_read_at_every_change() {
        let folder = Folder::made("made");
        let path = folder.at("front.state");
        let state = State::open(&path).unwrap();

        state.change(|_| {}).unwrap();
        let made = mode(&path);
        state.change(answered(json!("said: talk"))).unwrap();
        let changed = mode(&path);

        assert_eq!([made, changed], [0o600, 0o600], "{made:o} {changed:o}");
    }

    /// A file an older front left open to every user is its owner's alone from the next change, and
    /// so is one written over a draft that a start left as open as it stopped.
    ///
    /// Scenario: a state file and its draft, each `0644`, as an older front wrote them; the state
    /// is opened and changed once.
    ///
    /// Expected behavior:
    /// - the file's mode is `0600`, and it says what it was changed to;
    /// - no draft is left.
    #[cfg(unix)]
    #[test]
    fn a_file_an_older_front_left_open_is_closed_at_the_next_change() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = Folder::made("older");
        let (path, draft) = (folder.at("front.state"), folder.at("front.draft"));
        for (at, text) in [(&path, r#"{"tasks":{},"threads":{}}"#), (&draft, "half")] {
            std::fs::write(at, text).unwrap();
            std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o644)).unwrap();
        }

        let state = State::open(&path).unwrap();
        state.change(answered(json!("said: talk"))).unwrap();

        assert_eq!(mode(&path), 0o600, "{:o}", mode(&path));
        assert_eq!(State::open(&path).unwrap().kept(), state.kept());
        assert!(!draft.exists());
    }

    /// An answer is kept however deep it is nested, so that no agent's answer makes a file that the
    /// next start cannot open.
    ///
    /// Scenario: an answer nested 127 levels deep, the deepest that an answer is read; kept, and
    /// the file opened again.
    ///
    /// Expected behavior:
    /// - the file opens, and holds the same answer.
    #[test]
    fn an_answer_nested_as_deep_as_one_is_read_is_opened_again() {
        let folder = Folder::made("deep");
        let path = folder.at("front.state");
        let deepest = format!("{}{}", "[".repeat(127), "]".repeat(127));
        let answer: Value = serde_json::from_str(&deepest).unwrap();
        assert!(serde_json::from_str::<Value>(&format!("[{deepest}]")).is_err());
        let state = State::open(&path).unwrap();

        state.change(answered(answer)).unwrap();
        let again = State::open(&path).map(|state| state.kept());

        assert_eq!(again, Ok(state.kept()));
    }
}
