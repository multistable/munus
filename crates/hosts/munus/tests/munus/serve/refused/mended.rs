// SPDX-License-Identifier: Apache-2.0
//! A directory that a server served, left in each state that a start refuses: the note names the
//! file that is refused, `token` where the identity is development's and `lock` where calls are
//! known by issuers' tokens, and the change, or says what the path and the directory must be; and
//! that, done, serves the same ledger again. A restore refused for its data directory writes the
//! same note, under its own name.

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use super::super::missing;
use super::super::running::Running;
use super::{KEEPS, anchors_dev, inode};

/// The variables of a start whose calls are known by the tokens of an issuer whose keys no one
/// serves.
const ISSUERS: [(&str, &str); 3] = [
    ("MUNUS_OWNER", "pl:operator:7"),
    ("MUNUS_IDENTITY_KIND", "oidc"),
    (
        "MUNUS_IDENTITY_ISSUERS",
        r#"[{"issuer":"platform","jwks":"http://127.0.0.1:1/keys","audience":"munus-dev","prefix":"pl"}]"#,
    ),
];

/// How a start knows its callers, and in which mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Known {
    /// By the development token its directory keeps.
    Token,
    /// By an issuer's tokens, in development.
    Issuers,
    /// By an issuer's tokens, in production.
    Production,
}

impl Known {
    /// Returns the file of the data directory that a start locks.
    const fn file(self) -> &'static str {
        match self {
            Self::Token => "token",
            Self::Issuers | Self::Production => "lock",
        }
    }

    /// Returns the settings of a start: its variables, none for a development token.
    const fn variables(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Token => &[],
            Self::Issuers | Self::Production => &ISSUERS,
        }
    }

    /// Returns the mode of a start.
    const fn mode(self) -> &'static str {
        match self {
            Self::Token | Self::Issuers => "development",
            Self::Production => "production",
        }
    }

    /// Starts the built program on `data`, at a port of `127.0.0.1` that the system chooses.
    fn start(self, data: &Path) -> Running {
        let mut variables = self.variables().to_vec();
        if self == Self::Production {
            variables.push(("MUNUS_LISTEN_ADDRESS", "127.0.0.1"));
        }
        let words = ["--port", "0", "--mode", self.mode(), "--data"];
        let words = [&words[..], &[data.to_str().unwrap()]].concat();
        Running::start_with(Path::new(env!("CARGO_TARGET_TMPDIR")), &words, &variables)
    }
}

/// Gives what is at `path` the mode `bits`.
fn mode(path: &Path, bits: u32) {
    fs::set_permissions(path, Permissions::from_mode(bits)).unwrap();
}

/// A state that a start refuses: its name, the note's words where the file is `<file>`, its cause in
/// the refusal's details, and what
/// leaves a directory in it and what mends it, each given the folder that holds the directory and the
/// file's name.
struct State {
    /// Its name.
    name: &'static str,
    /// What the note says, whole, the file's name written `<file>`.
    note: &'static str,
    /// What the refusal's details give as its `cause`, whole.
    cause: &'static str,
    /// Leaves the directory in the state.
    left: fn(&Path, &str),
    /// Makes the change that the note names.
    mended: fn(&Path, &str),
}

/// The data directory's name in the folder of its test.
const DATA: &str = "data";

/// What the note says of a directory that keeps no file, whatever step of keeping one failed: what
/// the path and the directory must be.
const UNWRITTEN: &str = "a file could not be kept in the data directory: this user must be able to search its path, which must lead to a directory that this user owns and can read, write and search, or hold nothing, where this user can make one, on a volume that takes writes and hard links";

/// The cause of a directory that keeps no file, whatever step of keeping one failed.
const UNKEPT: &str = "A file could not be kept in the data directory, as where its path cannot be searched, leads through a file or to a link whose target is gone, or holds nothing where no directory can be made; where the directory cannot be written, as one that another user owns, or cannot be read and does not yet keep the file that a start locks there, `token` or `lock`; or where its volume takes no writes or no hard links.";

/// The states of a directory, or of the file a start locks there, that a start refuses.
const STATES: [State; 9] = [
    State {
        name: "shared",
        note: "the data directory lets group or others write to it, so another user could put a `<file>` there: this user must own it, and no other user be able to write to it, as with the mode 0700",
        cause: "Group or others may write to the data directory.",
        left: |folder, _| mode(&folder.join(DATA), 0o770),
        mended: |folder, _| mode(&folder.join(DATA), 0o700),
    },
    State {
        name: "unwritten",
        note: UNWRITTEN,
        cause: UNKEPT,
        left: |folder, _| mode(&folder.join(DATA), 0o500),
        mended: |folder, _| mode(&folder.join(DATA), 0o700),
    },
    State {
        name: "unsearched",
        note: UNWRITTEN,
        cause: UNKEPT,
        left: |folder, _| mode(folder, 0o600),
        mended: |folder, _| mode(folder, 0o700),
    },
    State {
        name: "dangling",
        note: UNWRITTEN,
        cause: UNKEPT,
        left: |folder, _| {
            fs::rename(folder.join(DATA), folder.join("away")).unwrap();
            symlink(folder.join("gone"), folder.join(DATA)).unwrap();
        },
        mended: |folder, _| fs::rename(folder.join("away"), folder.join("gone")).unwrap(),
    },
    State {
        name: "under-a-file",
        note: UNWRITTEN,
        cause: UNKEPT,
        left: |folder, _| {
            fs::rename(folder, folder.with_extension("away")).unwrap();
            fs::write(folder, "notes\n").unwrap();
        },
        mended: |folder, _| {
            fs::remove_file(folder).unwrap();
            fs::rename(folder.with_extension("away"), folder).unwrap();
        },
    },
    State {
        name: "link",
        note: "the data directory's `<file>` is a link, or was replaced as it was read: remove it, so that a new one is made there",
        cause: "The file that a start locks in the data directory, `token` or `lock`, is a link, or was replaced as it was read.",
        left: |folder, file| {
            fs::rename(folder.join(DATA).join(file), folder.join("elsewhere")).unwrap();
            symlink(folder.join("elsewhere"), folder.join(DATA).join(file)).unwrap();
        },
        mended: |folder, file| fs::remove_file(folder.join(DATA).join(file)).unwrap(),
    },
    State {
        name: "unusual",
        note: "the data directory's `<file>` is not a regular file: remove it, so that a new one is made there",
        cause: "The file that a start locks in the data directory, `token` or `lock`, is not a regular file.",
        left: |folder, file| {
            fs::remove_file(folder.join(DATA).join(file)).unwrap();
            fs::create_dir(folder.join(DATA).join(file)).unwrap();
        },
        mended: |folder, file| fs::remove_dir(folder.join(DATA).join(file)).unwrap(),
    },
    State {
        name: "exposed",
        note: "the data directory's file `<file>` grants group or others access: make it 0600, or remove it",
        cause: "The file that a start locks in the data directory, `token` or `lock`, is open to group or others.",
        left: |folder, file| mode(&folder.join(DATA).join(file), 0o644),
        mended: |folder, file| mode(&folder.join(DATA).join(file), 0o600),
    },
    State {
        name: "unreadable",
        note: "this user cannot read the data directory's file `<file>`: make it 0600, or remove it",
        cause: "The file that a start locks in the data directory, `token` or `lock`, could not be read.",
        left: |folder, file| mode(&folder.join(DATA).join(file), 0o000),
        mended: |folder, file| mode(&folder.join(DATA).join(file), 0o600),
    },
];

/// The state of a token's file alone: a lock holds nothing.
const SPOILT: State = State {
    name: "spoilt",
    note: "the data directory's file `<file>` holds no development token: remove it, so that a new one is made there",
    cause: "The data directory's file `token` holds no development token.",
    left: |folder, file| fs::write(folder.join(DATA).join(file), "").unwrap(),
    mended: |folder, file| fs::remove_file(folder.join(DATA).join(file)).unwrap(),
};

/// Returns a folder of the test's own named by `name`, whose directory [`DATA`] a start known by
/// `known` served, and was killed.
fn served(name: &str, known: Known) -> PathBuf {
    let folder = missing(name);
    let _away = missing(&format!("{name}.away"));
    fs::create_dir(&folder).unwrap();
    mode(&folder, 0o700);
    let mut first = known.start(&folder.join(DATA));
    assert!(first.ready().is_some(), "{name}: {}", first.err());
    first.killed();
    folder
}

/// What the starts of one directory came to, once a state was left in it and once it was mended.
#[derive(Debug, PartialEq, Eq)]
struct Came {
    /// The state.
    state: &'static str,
    /// The code the second start exited with.
    code: Option<i32>,
    /// Each line it printed: the command it names, its reason, its details and its fix.
    printed: Vec<[Value; 4]>,
    /// What it wrote to standard error, whole.
    err: String,
    /// Whether the third start served; what it wrote to standard error where it did not.
    served: Result<(), String>,
    /// Whether it served the same ledger, and whether the anchor holds the space.
    kept: (bool, bool),
}

/// Leaves a directory that a start known by `known` served in each of `states`, starts it, mends it
/// as the state says and starts it once more, each time in a directory of its own; and returns what
/// each came to.
fn came<'s>(known: Known, states: impl IntoIterator<Item = &'s State>) -> Vec<Came> {
    let states = states.into_iter().map(|state| {
        let folder = served(&format!("munus-mended-{known:?}-{}", state.name), known);
        let data = folder.join(DATA);
        let ledger = inode(&data.join("ledger"));

        (state.left)(&folder, known.file());
        let mut second = known.start(&data);
        let code = second.ended().and_then(|status| status.code());
        let (printed, err) = (second.out_once(|_| false), second.err());
        // Mended before anything is asserted, so that the next run can remove it.
        (state.mended)(&folder, known.file());
        let third = known.start(&data);

        let lines = printed.lines().map(|line| {
            let line: Value = serde_json::from_str(line).unwrap_or_else(|_| line.into());
            ["/command", "/error/reason", "/error/details", "/fix"]
                .map(|at| line.pointer(at).cloned().unwrap_or_else(|| line.clone()))
        });
        Came {
            state: state.name,
            code,
            printed: lines.collect(),
            err,
            served: third.ready().map(|_| ()).ok_or_else(|| third.err()),
            kept: (inode(&data.join("ledger")) == ledger, anchors_dev(&data)),
        }
    });
    states.collect()
}

/// What [`came`] returns where each of `states` is refused with its own note, the file that a start
/// known by `known` locks named in it, and the same ledger is served once it is mended.
fn mended<'s>(known: Known, states: impl IntoIterator<Item = &'s State>) -> Vec<Came> {
    let states = states.into_iter().map(|state| Came {
        state: state.name,
        code: Some(1),
        printed: vec![[
            "serve".into(),
            "data_unusable".into(),
            json!({ "cause": state.cause }),
            KEEPS.into(),
        ]],
        err: format!(
            "note: `munus serve` did not start: {}.\n",
            state.note.replace("<file>", known.file())
        ),
        served: Ok(()),
        kept: (true, true),
    });
    states.collect()
}

/// Each of `states` that did not come to what it must, known by `known`: what it came to ([`came`])
/// beside what it must ([`mended`]); none where every state is refused and served again as it must
/// be. Only these are returned, so that a failure names the states that differ.
fn unlike<'s>(
    known: Known,
    states: impl IntoIterator<Item = &'s State, IntoIter: Clone>,
) -> Vec<[Came; 2]> {
    let states = states.into_iter();
    let (came, mended) = (came(known, states.clone()), mended(known, states));
    assert_eq!(came.len(), mended.len());
    (came.into_iter().zip(mended))
        .filter(|(came, must)| came != must)
        .map(<[Came; 2]>::from)
        .collect()
}

/// Each state of a served directory that a start refuses is mended by the change its note names,
/// and the same ledger is served again, where the start is known by its development token.
///
/// Scenario: a directory of the test's own that the built program served, known by its development
/// token; left in each of the nine states of [`STATES`], and holding no token; started again; mended
/// as the note says, or made what it says the directory must be; and started once more. What varies
/// is the state. How callers are known is a test's own, so that each takes a share of the time.
///
/// Expected behavior:
/// - each second start prints one line, the refusal `data_unusable` of `serve`, and exits `1`, its
///   details, whole, the state's `cause`, and its fix that the directory is kept;
/// - its standard error is, whole, one note that names `token` or the directory, and the change;
/// - each third start serves the same ledger, whose space its anchor holds.
#[test]
fn each_refused_state_is_mended_and_served_again_where_calls_are_known_by_the_token() {
    let states = STATES.iter().chain([&SPOILT]);

    assert_eq!(unlike(Known::Token, states), Vec::<[Came; 2]>::new());
}

/// The same where the callers are known by an issuer's tokens, in development.
///
/// Scenario: as above, in the nine states of [`STATES`].
///
/// Expected behavior:
/// - each second start is refused as above, its note naming `lock` or the directory;
/// - each third start serves the same ledger, whose space its anchor holds.
#[test]
fn each_refused_state_is_mended_and_served_again_where_calls_are_known_by_an_issuer() {
    assert_eq!(unlike(Known::Issuers, &STATES), Vec::<[Came; 2]>::new());
}

/// The same where the callers are known by an issuer's tokens, in production.
///
/// Scenario: as above, in the nine states of [`STATES`].
///
/// Expected behavior:
/// - each second start is refused as above, its note naming `lock` or the directory;
/// - each third start serves the same ledger, whose space its anchor holds.
#[test]
fn each_refused_state_is_mended_and_served_again_in_production() {
    assert_eq!(unlike(Known::Production, &STATES), Vec::<[Came; 2]>::new());
}

/// A data directory that is missing where this user can make none is refused, its note saying what
/// its path must be; and once this user can write there, the start makes it.
///
/// Scenario: a folder of the test's own of `0500`, given to the built program as `--data` with one
/// name more, where nothing is; then the same with the folder of `0700`.
///
/// Expected behavior:
/// - the first start exits `1` with the refusal `data_unusable`, and its standard error is,
///   asserted whole, the note of a file that could not be kept;
/// - the second serves.
#[test]
fn a_directory_that_this_user_cannot_make_is_refused_and_made_once_it_can() {
    let folder = missing("munus-unmade-directory");
    fs::create_dir(&folder).unwrap();
    mode(&folder, 0o500);

    let mut first = Known::Token.start(&folder.join(DATA));
    let code = first.ended().and_then(|status| status.code());
    let (printed, err) = (first.out_once(|_| false), first.err());
    mode(&folder, 0o700);
    let second = Known::Token.start(&folder.join(DATA));

    let refusal: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(
        (code, &refusal["error"]["reason"]),
        (Some(1), &"data_unusable".into())
    );
    assert_eq!(
        err,
        format!("note: `munus serve` did not start: {UNWRITTEN}.\n")
    );
    assert!(second.ready().is_some(), "{}", second.err());
}

/// Runs the built program with `words` as `known` sets it, and returns its exit code, its one line
/// read as JSON, and its standard error.
pub(super) fn ran(known: Known, words: &[&str]) -> (Option<i32>, Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(env!("CARGO_TARGET_TMPDIR"))
        .env_clear()
        .envs(known.variables().iter().copied())
        .output()
        .unwrap();
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A restore refused for its data directory says why on standard error, as a start does, under its
/// own name; and once the change is made, the same line plans.
///
/// Scenario: a directory of the test's own that the built program served, known by its development
/// token, then by an issuer's tokens in production; copied by `munus backup`; left in each of the
/// nine states of [`STATES`]; `munus restore --plan` of the copy there; the change of the note
/// made; and the same line again.
///
/// Expected behavior:
/// - each first restore exits `1` with the refusal `data_unusable` of `restore`, its details,
///   whole, the `cause` a start gives, and its fix that the directory is kept;
/// - its standard error is, asserted whole, one note that `munus restore` was refused, with what a
///   start's note says;
/// - each second exits `0`, and its standard error is empty.
#[test]
fn a_restore_refused_for_its_data_directory_says_why_as_a_start_does() {
    for known in [Known::Token, Known::Production] {
        let folder = served(&format!("munus-mended-restore-{known:?}"), known);
        let (data, copy) = (folder.join(DATA), folder.join("copy"));
        let (data_word, copy_word) = (data.to_str().unwrap(), copy.to_str().unwrap());
        let mode_words = ["--mode", known.mode(), "--data", data_word];
        let backup = [&["backup"], &mode_words[..], &["--to", copy_word]].concat();
        let backed = ran(known, &backup);
        assert_eq!(backed.0, Some(0), "{backed:?}");
        let restore = [&["restore", "--plan", "--from", copy_word], &mode_words[..]].concat();
        for state in &STATES {
            let case = format!("{known:?} {}", state.name);
            let _absent = fs::remove_file(folder.join("elsewhere"));

            (state.left)(&folder, known.file());
            let (code, refusal, err) = ran(known, &restore);
            (state.mended)(&folder, known.file());
            let (planned, _, quiet) = ran(known, &restore);

            assert_eq!(
                (code, &refusal["command"], &refusal["error"]["reason"]),
                (Some(1), &"restore".into(), &"data_unusable".into()),
                "{case}"
            );
            assert_eq!(
                refusal["error"]["details"],
                json!({ "cause": state.cause }),
                "{case}"
            );
            assert_eq!(refusal["fix"], KEEPS, "{case}");
            assert_eq!(
                err,
                format!(
                    "note: `munus restore` was refused: {}.\n",
                    state.note.replace("<file>", known.file())
                ),
                "{case}"
            );
            assert_eq!((planned, quiet.as_str()), (Some(0), ""), "{case}");
        }
    }
}
