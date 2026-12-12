// SPDX-License-Identifier: Apache-2.0
//! A session's file, outside every repository: `sessions/<key>.json` in the state directory, the
//! key spelt as one file's name, which
//! is `MUNUS_STATE_DIR` for tests, else `$XDG_STATE_HOME/munus`, else `~/.local/state/munus`
//!. The directories are made `0700` and each file `0600`; a write takes the lock of
//! `<key>.lock` beside it, writes a draft under a name drawn at random, flushes it, renames it
//! into place and flushes the directory, so that two leaves writing at once leave one whole file
//! and a reader never sees half of one. It holds no token: a leaf reads the token at each call
//! from the data directory the file names.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Stopped;
use super::kept::Kept;
use crate::command::{digits, drawn};
use crate::{Error, Random, World};

/// The variable that names the state directory, for tests alone.
pub const STATE_DIR: &str = "MUNUS_STATE_DIR";

/// The format the file is written in, which a reader of another refuses.
const FORMAT: u64 = 1;

/// The mode of the state directory and of its `sessions`: its owner alone enters them.
#[cfg(unix)]
const OWNER_ONLY_DIRECTORY: u32 = 0o700;

/// The mode of a session's file, its draft and its lock: its owner alone reads and writes them.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// The longest name, in bytes, that a file system holds for a file: 255 on Linux's and macOS's.
const NAME_MAX: usize = 255;

/// What the longest file of a key adds to its name: a draft's `.json.<16 hexadecimal digits>.draft`.
const DRAFT: usize = ".json.".len() + 16 + ".draft".len();

/// The longest name, in characters, that a key may be kept under, so that its draft's name fits.
pub const NAMED_MAX: usize = NAME_MAX - DRAFT;

/// Returns whether a session can be kept at `key`: whether its name, and so its draft's, fits in
/// the longest name a file system holds.
///
/// # Examples
///
/// ```
/// use munus_cli::session::holds;
///
/// assert!(holds("bo"));
/// assert!(holds(&"€".repeat(25)));
/// assert!(!holds(&"€".repeat(26)));
/// ```
#[must_use]
pub fn holds(key: &str) -> bool {
    named(key).len() <= NAMED_MAX
}

/// What a session's file holds: where its server is and what it serves, the data directory its
/// token is read from, who it is and the seat and hold it took, the worktree it was registered in
/// and the start's `MUNUS_SESSION`, its turn's nonce, count and open turn, and the acts whose
/// answer was lost, each with its literal retry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// The key the session is kept at.
    pub key: String,
    /// The server's URL, `http://127.0.0.1:<port>`.
    pub server: String,
    /// The space the server serves.
    pub space: String,
    /// The server's data directory, whose `token` a leaf reads at each call.
    pub data: PathBuf,
    /// The principal it calls as: its key.
    pub principal: String,
    /// The seat it took, `<role>/<key>`.
    pub seat: String,
    /// The hold its take of the seat began; none while that take's answer is lost.
    pub hold: Option<String>,
    /// The worktree it was registered in, where it was registered in one.
    pub worktree: Option<PathBuf>,
    /// The start's `MUNUS_SESSION`, where one was set.
    pub session: Option<String>,
    /// The nonce its turns are named by, 64 random bits as hexadecimal digits.
    pub nonce: String,
    /// How many turns it has named.
    pub count: u64,
    /// The turn that is open, by its name, `<nonce>-<count>`, which an act names unless it says
    /// `--turn none`; none where no turn is open.
    pub open: Option<String>,
    /// The tasks the open turn's pulls name, by their ids: each the session holds there and has
    /// not seen ended, written before a pull is sent.
    pub named: Vec<String>,
    /// The tasks the open turn's pulls showed, by their ids.
    pub shown: Vec<String>,
    /// The tasks the session took, by their ids, which a pull of new work takes no more.
    pub taken: Vec<String>,
    /// Its acts whose answer was lost, each kept with its literal retry until an answer decides
    /// it.
    pub unsure: Vec<Kept>,
}

impl Session {
    /// Returns the file's JSON value.
    #[must_use]
    pub fn value(&self) -> Value {
        json!({
            "format": FORMAT,
            "key": self.key,
            "server": self.server,
            "space": self.space,
            "data": self.data.to_string_lossy(),
            "principal": self.principal,
            "seat": self.seat,
            "hold": self.hold,
            "worktree": self.worktree.as_ref().map(|path| path.to_string_lossy()),
            "session": self.session,
            "turn": {
                "nonce": self.nonce,
                "count": self.count,
                "open": self.open,
                "named": self.named,
                "shown": self.shown,
            },
            "taken": self.taken,
            "unsure": self.unsure.iter().map(Kept::value).collect::<Vec<Value>>(),
        })
    }

    /// Returns the session the JSON value `value` holds, or none where it holds none of this
    /// format.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let path = |key: &str| value.get(key).and_then(Value::as_str).map(PathBuf::from);
        if value.get("format").and_then(Value::as_u64) != Some(FORMAT) {
            return None;
        }
        let turn = value.get("turn")?;
        Some(Self {
            key: text("key")?,
            server: text("server")?,
            space: text("space")?,
            data: path("data")?,
            principal: text("principal")?,
            seat: text("seat")?,
            hold: text("hold"),
            worktree: path("worktree"),
            session: text("session"),
            nonce: turn.get("nonce").and_then(Value::as_str)?.to_owned(),
            count: turn.get("count").and_then(Value::as_u64)?,
            open: turn.get("open").and_then(Value::as_str).map(str::to_owned),
            named: texts(turn.get("named")),
            shown: texts(turn.get("shown")),
            taken: texts(value.get("taken")),
            unsure: (value.get("unsure")?.as_array()?.iter())
                .map(Kept::read)
                .collect::<Option<_>>()?,
        })
    }
}

/// Returns the texts of the list `list`, none where it is missing or holds no text.
fn texts(list: Option<&Value>) -> Vec<String> {
    (list.and_then(Value::as_array).into_iter().flatten())
        .filter_map(|text| text.as_str().map(str::to_owned))
        .collect()
}

/// Returns the state directory of `world`: `MUNUS_STATE_DIR`, else `$XDG_STATE_HOME/munus` where
/// that is absolute, else `$HOME/.local/state/munus`; none where neither is set.
#[must_use]
pub fn state_directory(world: &World) -> Option<PathBuf> {
    let set = |name| {
        world
            .variable(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    set(STATE_DIR)
        .or_else(|| {
            set("XDG_STATE_HOME")
                .filter(|path| path.is_absolute())
                .map(|path| path.join("munus"))
        })
        .or_else(|| set("HOME").map(|home| home.join(".local/state/munus")))
}

/// The directory a world's sessions are kept in, made where it is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sessions(PathBuf);

impl Sessions {
    /// Returns the sessions of the state directory `state`, `state/sessions`, each directory made
    /// `0700` where it is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when it cannot be made.
    pub fn at(state: &Path) -> Result<Self, Error> {
        let directory = state.join("sessions");
        let mut builder = DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, OWNER_ONLY_DIRECTORY);
        builder.create(&directory).map_err(|_| Error::Session)?;
        Ok(Self(directory))
    }

    /// Returns the sessions of the state directory `state`, `state/sessions`, as they stand, made
    /// nowhere: what a leaf that only reads looks at.
    #[must_use]
    pub fn of(state: &Path) -> Self {
        Self(state.join("sessions"))
    }

    /// Returns the path of the session's file at `key`.
    #[must_use]
    pub fn file(&self, key: &str) -> PathBuf {
        self.0.join(format!("{}.json", named(key)))
    }

    /// Returns the user that owns the directory, which made it: the user a token's file must be
    /// owned by. Off Unix, `0`.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when it cannot be read.
    pub fn owner(&self) -> Result<u32, Error> {
        let seen = fs::metadata(&self.0).map_err(|_| Error::Session)?;
        #[cfg(unix)]
        return Ok(std::os::unix::fs::MetadataExt::uid(&seen));
        #[cfg(not(unix))]
        return Ok(0);
    }

    /// Returns the session kept at `key`, or none where no file is there, or none can be: a key that
    /// [`holds`] refuses.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when the file cannot be read, or holds no session.
    pub fn read(&self, key: &str) -> Result<Option<Session>, Error> {
        if !holds(key) {
            return Ok(None);
        }
        let text = match fs::read_to_string(self.file(key)) {
            Ok(text) => text,
            Err(failed) if failed.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Error::Session),
        };
        let value: Value = serde_json::from_str(&text).map_err(|_| Error::Session)?;
        Session::read(&value).map(Some).ok_or(Error::Session)
    }

    /// Writes `session` at its key, whole: under the lock of `<key>.lock`, to a draft named at
    /// random from `random`, flushed, renamed into place, and the directory flushed.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when the session's key is one [`holds`] refuses, or a step fails, and
    /// [`Error::Random`] when the draft's name cannot be drawn; the draft is removed.
    pub fn write(&self, session: &Session, random: &dyn Random) -> Result<(), Error> {
        let lock = self.locked(&session.key)?;
        let written = self.put(session, random);
        drop(lock);
        written
    }

    /// Changes the session at `key` as `change` says, under the key's lock from its read to its
    /// write, so that no other leaf writes it between: `change` is given the session kept there,
    /// where one is, and says whether to keep the file as it is, write a session in its place, or
    /// remove it, and what to return.
    ///
    /// # Errors
    ///
    /// What `change` stops with; [`Error::Session`] when the key is one [`holds`] refuses, or the
    /// file cannot be read, written or removed; [`Error::Random`] when a draft's name cannot be
    /// drawn.
    pub fn change<R>(
        &self,
        key: &str,
        random: &dyn Random,
        change: impl FnOnce(Option<Session>) -> Result<(Change, R), Stopped>,
    ) -> Result<R, Stopped> {
        let lock = self.locked(key)?;
        let (change, returned) = change(self.read(key)?)?;
        match change {
            Change::Keep => {}
            Change::Write(session) => self.put(&session, random)?,
            Change::Remove => match fs::remove_file(self.file(key)) {
                Ok(()) => {}
                Err(failed) if failed.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return Err(Stopped::Fault(Error::Session)),
            },
        }
        drop(lock);
        Ok(returned)
    }

    /// Returns the lock of the session at `key`, taken: `<key>.lock`, made `0600` where it is
    /// missing.
    fn locked(&self, key: &str) -> Result<File, Error> {
        if !holds(key) {
            return Err(Error::Session);
        }
        let lock = owner_only(OpenOptions::new().write(true).create(true).truncate(false))
            .open(self.0.join(format!("{}.lock", named(key))))
            .map_err(|_| Error::Session)?;
        lock.lock().map_err(|_| Error::Session)?;
        Ok(lock)
    }

    /// Writes `session` at its key, whole, its lock held by the caller: to a draft named at random
    /// from `random`, flushed, renamed into place, and the directory flushed; the draft is removed
    /// where a step fails.
    fn put(&self, session: &Session, random: &dyn Random) -> Result<(), Error> {
        let draft = self.0.join(format!(
            "{}.json.{}.draft",
            named(&session.key),
            digits(&drawn::<8>(random)?)
        ));
        let written = written(&draft, &format!("{}\n", session.value()))
            .and_then(|()| fs::rename(&draft, self.file(&session.key)))
            .and_then(|()| File::open(&self.0)?.sync_all());
        if written.is_err() {
            let _ = fs::remove_file(&draft);
        }
        written.map_err(|_| Error::Session)
    }
}

/// What [`Sessions::change`] does with a session's file once its change has read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Leaves the file as it is, or where it is, none.
    Keep,
    /// Writes this session in its place.
    Write(Box<Session>),
    /// Removes it.
    Remove,
}

/// Returns the name that `key` is kept under in `sessions`: each lower-case letter or digit of
/// ASCII, `-`, `_`, and a `.` after the first letter as it is, and each other byte, a capital
/// among them, as `%` and two capital hexadecimal digits. So no key names a file outside
/// `sessions`, and no two keys give names that differ at all, or differ only in case, which a file
/// system that ignores case would read as one.
pub(crate) fn named(key: &str) -> String {
    key.bytes()
        .enumerate()
        .map(|(at, byte)| {
            let kept = byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || byte == b'-'
                || byte == b'_'
                || (byte == b'.' && at > 0);
            if kept {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Writes `text` to a new file at `draft` with the mode `0600`, and flushes it.
fn written(draft: &Path, text: &str) -> io::Result<()> {
    let mut file = owner_only(OpenOptions::new().write(true).create_new(true)).open(draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Returns `options` with the mode `0600` where a file is made.
fn owner_only(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, OWNER_ONLY);
    options
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::named;

    /// The letters the enumerated keys are made of: lower-case and capital letters, the two kinds
    /// of hexadecimal digit an escape may hold, the escape's own `%`, the kept punctuation, `/`,
    /// and a letter beyond ASCII in either case.
    const LETTERS: [char; 18] = [
        'a', 'A', 'b', 'B', 'e', 'E', 'f', 'F', '0', '2', '4', '%', '.', '-', '_', '/', 'é', 'É',
    ];

    /// Returns the key that `name` spells, read in either case: each `%` and two hexadecimal
    /// digits as their byte, and each other letter as itself in lower case, as a name keeps no
    /// capital; none where it spells no text.
    fn read(name: &str) -> Option<String> {
        let mut bytes = Vec::new();
        let mut letters = name.chars();
        while let Some(letter) = letters.next() {
            if letter == '%' {
                let digits: String = [letters.next()?, letters.next()?].iter().collect();
                bytes.push(u8::from_str_radix(&digits, 16).ok()?);
            } else {
                bytes.push(u8::try_from(letter.to_ascii_lowercase()).ok()?);
            }
        }
        String::from_utf8(bytes).ok()
    }

    /// A key is kept under the name of one file in `sessions`, and no two keys under one.
    ///
    /// Scenario: the names of ten keys: plain ones, two that differ only in case, ones that climb
    /// out of `sessions`, one that names a file at the root, one that spells that name's escape,
    /// and one of a letter beyond ASCII.
    ///
    /// Expected behavior:
    /// - `ana`, `a.b-c_d` and `bo` are kept as they are, and `Bo` is `%42o`;
    /// - `.`, `..` and `../up` lose their leading `.` and every `/`: `%2E`, `%2E.`, `%2E.%2Fup`;
    /// - `/etc` is `%2Fetc`, and `%2Fetc` is `%252%46etc`, so the two differ;
    /// - `é` is spelt by its two bytes, `%C3%A9`.
    #[test]
    fn a_key_is_kept_under_one_file_s_name() {
        let keys = [
            "ana", "a.b-c_d", "Bo", "bo", ".", "..", "../up", "/etc", "%2Fetc", "é",
        ];

        let names: Vec<String> = keys.into_iter().map(named).collect();

        assert_eq!(
            names,
            [
                "ana",
                "a.b-c_d",
                "%42o",
                "bo",
                "%2E",
                "%2E.",
                "%2E.%2Fup",
                "%2Fetc",
                "%252%46etc",
                "%C3%A9"
            ]
        );
    }

    /// No two keys give names that differ only in case, as a file system that ignores case reads
    /// them.
    ///
    /// Scenario: every key of one to three letters of [`LETTERS`], 6,174 keys, each named and its
    /// name folded to ASCII's lower case.
    ///
    /// Expected behavior:
    /// - the folded names are 6,174: no two keys share one.
    #[test]
    fn no_two_keys_give_names_that_differ_only_in_case() {
        let mut keys: Vec<String> = LETTERS.iter().map(char::to_string).collect();
        for length in 1..3 {
            let shorter: Vec<String> = (keys.iter())
                .filter(|key| key.chars().count() == length)
                .cloned()
                .collect();
            for key in shorter {
                keys.extend(LETTERS.iter().map(|letter| format!("{key}{letter}")));
            }
        }

        let folded: HashSet<String> = (keys.iter())
            .map(|key| named(key).to_ascii_lowercase())
            .collect();

        assert_eq!((keys.len(), folded.len()), (6_174, 6_174));
    }

    /// Any key is read back from its name in either case, so the name, folded or not, keeps the
    /// whole key: two keys never share a name on any file system that folds ASCII's case.
    ///
    /// Scenario: 2,000 keys of one to twenty letters drawn by a fixed xorshift from ASCII's
    /// printable letters and four beyond it, of two, three and four bytes; each named, its name
    /// taken in lower case and in capitals, and read back.
    ///
    /// Expected behavior:
    /// - each name, in either case, reads back as its key.
    #[test]
    fn any_key_is_read_back_from_its_name_in_either_case() {
        let beyond = ['é', 'É', '€', '𝄞'];
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut draw = move |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let keys: Vec<String> = (0..2_000)
            .map(|_| {
                (0..=draw(20))
                    .map(|_| match draw(99) {
                        at @ 0..95 => char::from(b' ' + u8::try_from(at).unwrap_or(0)),
                        at => beyond
                            .get(usize::try_from(at - 95).unwrap_or(0))
                            .copied()
                            .unwrap_or('é'),
                    })
                    .collect()
            })
            .collect();

        let unread: Vec<&String> = (keys.iter())
            .filter(|key| {
                let name = named(key);
                read(&name.to_ascii_lowercase()).as_ref() != Some(*key)
                    || read(&name.to_ascii_uppercase()).as_ref() != Some(*key)
            })
            .collect();

        assert!(unread.is_empty(), "{unread:?}");
    }
}
