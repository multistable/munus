// SPDX-License-Identifier: Apache-2.0
//! The data directory on a real file system: a kept token is reused only from
//! a regular file that is no link and grants group and others nothing, in a
//! directory neither may write, reached through a link or not; every other
//! start is refused with the change that clears it, and leaves the directory
//! as it is; a token is never written through what is at its path, leaves no
//! draft beside it, and carries its 128 bits.

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use munus_cli::serve::Token;
use munus_cli::{Colour, Error, Settings, Streams, SystemClock, Unkept};
use serde_json::{Value, json};

use super::{answered, fresh};
use crate::planted::Failed;

/// A token of the token's form, which a case keeps.
pub(super) const KEPT: &str = "dev_0123456789abcdef0123456789abcdef";

/// Gives `path` the mode `mode`.
pub(super) fn mode(path: &Path, mode: u32) -> Result<(), Failed> {
    fs::set_permissions(path, Permissions::from_mode(mode))?;
    Ok(())
}

/// Writes `text` to `file` with the mode `bits`.
pub(super) fn file(file: &Path, text: &str, bits: u32) -> Result<(), Failed> {
    fs::write(file, text)?;
    mode(file, bits)
}

/// Returns each entry under `folder`, in order: its path under `folder`, its kind, its mode
/// and what it holds, a file's text or a link's target.
pub(super) fn state(folder: &Path) -> Result<Vec<String>, Failed> {
    let mut found = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let seen = fs::symlink_metadata(&path)?;
        let name = path.strip_prefix(folder)?.display().to_string();
        let bits = seen.permissions().mode() & 0o777;
        if seen.file_type().is_symlink() {
            found.push(format!("{name} link {}", fs::read_link(&path)?.display()));
        } else if seen.is_dir() {
            found.push(format!("{name} directory {bits:o}"));
            for inner in state(&path)? {
                found.push(format!("{name}/{inner}"));
            }
        } else {
            found.push(format!(
                "{name} file {bits:o} {:?}",
                fs::read_to_string(&path)?
            ));
        }
    }
    Ok(found)
}

/// Returns what the outermost writer gives for `serve --data <data>`: its status, its line
/// and its standard error.
pub(super) fn started(data: &Path) -> Result<(u8, Value, String), Failed> {
    let data = data
        .to_str()
        .ok_or("a path of the build's folder in UTF-8")?;
    let words = ["serve".to_owned(), "--data".to_owned(), data.to_owned()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let tree = munus_cli::tree()?;
    let status = {
        let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
        munus_cli::run(
            Ok(&tree),
            &words,
            &Settings::default(),
            &SystemClock,
            &mut streams,
        )
    };
    Ok((
        status,
        serde_json::from_slice(&out)?,
        String::from_utf8(err)?,
    ))
}

/// A case: its name, how it lays out its folder, whose directory `data` is given as
/// `--data`, and the note the start's refusal ends with.
type Case = (
    &'static str,
    Box<dyn Fn(&Path) -> Result<(), Failed>>,
    &'static str,
);

/// Returns each case of a directory of `0700` whose token's file grants the group the bits the
/// case gives.
fn granted_to_the_group() -> Vec<Case> {
    [("group-read", 0o640), ("group-write", 0o620)]
        .map(|(name, bits)| -> Case {
            let lay_out = move |folder: &Path| {
                fs::create_dir(folder.join("data"))?;
                file(&folder.join("data/token"), &format!("{KEPT}\n"), bits)?;
                mode(&folder.join("data"), 0o700)
            };
            (
                name,
                Box::new(lay_out),
                "the data directory's file `token` grants group or others access: make it 0600, or remove it",
            )
        })
        .into()
}

/// Returns each case of a data directory whose token another user could read or change.
fn cases() -> Vec<Case> {
    vec![
        (
            "lax",
            Box::new(|folder| {
                fs::create_dir(folder.join("data"))?;
                mode(&folder.join("data"), 0o755)?;
                file(&folder.join("data/token"), &format!("{KEPT}\n"), 0o644)
            }),
            "the data directory's file `token` grants group or others access: make it 0600, or remove it",
        ),
        (
            "link",
            Box::new(|folder| {
                fs::create_dir(folder.join("data"))?;
                fs::create_dir(folder.join("elsewhere"))?;
                file(
                    &folder.join("elsewhere/planted"),
                    &format!("{KEPT}\n"),
                    0o600,
                )?;
                symlink(folder.join("elsewhere/planted"), folder.join("data/token"))?;
                mode(&folder.join("data"), 0o755)
            }),
            "the data directory's `token` is a link, or was replaced as it was read: remove it, so that a new one is made there",
        ),
        (
            "dangling",
            Box::new(|folder| {
                fs::create_dir(folder.join("data"))?;
                symlink(folder.join("absent"), folder.join("data/token"))?;
                mode(&folder.join("data"), 0o700)
            }),
            "the data directory's `token` is a link, or was replaced as it was read: remove it, so that a new one is made there",
        ),
        (
            "group",
            Box::new(|folder| {
                fs::create_dir(folder.join("data"))?;
                file(&folder.join("data/token"), &format!("{KEPT}\n"), 0o600)?;
                mode(&folder.join("data"), 0o770)
            }),
            "the data directory lets group or others write to it, so another user could put a `token` there: this user must own it, and no other user be able to write to it, as with the mode 0700",
        ),
        (
            "world",
            Box::new(|folder| {
                fs::create_dir(folder.join("data"))?;
                mode(&folder.join("data"), 0o777)
            }),
            "the data directory lets group or others write to it, so another user could put a `token` there: this user must own it, and no other user be able to write to it, as with the mode 0700",
        ),
        (
            "folder",
            Box::new(|folder| {
                fs::create_dir_all(folder.join("data/token"))?;
                mode(&folder.join("data"), 0o700)
            }),
            "the data directory's `token` is not a regular file: remove it, so that a new one is made there",
        ),
        (
            "file",
            Box::new(|folder| file(&folder.join("data"), "notes\n", 0o600)),
            "the data directory's path holds something that is not a directory: leave it as it is, and name a directory, or a path where nothing is",
        ),
    ]
}

/// A kept token that another user could read or change is refused with the change that clears
/// it, and the directory is left as it is.
///
/// Scenario: a table of nine folders of the test's own, each holding a directory `data`
/// given as `--data` to `serve` through the outermost writer: a token's file of the mode
/// `0644` in a directory of `0755`; one of `0640` and one of `0620`, which grant the group
/// alone, each in a directory of `0700`; a token that is a link to a file of `0600`
/// elsewhere; a token that is a link to nothing; a directory of `0770` and one of `0777`, the
/// first holding a token of `0600`; a token that is a directory; and a `data` that is a file.
/// What varies is the case.
///
/// Expected behavior:
/// - each start refuses `data_unusable`, exit class 1;
/// - its note, asserted whole, names what is wrong and the change that clears it;
/// - every entry of the folder, its kind, mode and what it holds, is as it was before the
///   start: nothing is made, written, followed into or given another mode.
#[test]
fn a_kept_token_another_user_could_read_or_change_is_refused_with_its_change_and_left_as_it_is()
-> Result<(), Failed> {
    for (name, lay_out, note) in cases().into_iter().chain(granted_to_the_group()) {
        let folder = fresh(&format!("serve-unkept-{name}"))?;
        fs::create_dir_all(&folder)?;
        mode(&folder, 0o755)?;
        lay_out(&folder)?;
        let before = state(&folder)?;
        let (status, line, err) = started(&folder.join("data"))?;
        assert_eq!(
            (status, &line["error"]["reason"]),
            (1, &json!("data_unusable")),
            "{name}"
        );
        assert_eq!(
            err,
            format!("note: `munus serve` did not start: {note}.\n"),
            "{name}"
        );
        assert_eq!(state(&folder)?, before, "{name}");
    }
    Ok(())
}

/// A link at `--data` is held by what it names, and the directory it names is left as it is.
///
/// Scenario: two folders of the test's own, each holding a directory `named` and a link `data`
/// to it, given as `--data` to `serve`: in one, `named` is of `0777`; in the other, of `0700`,
/// and holds a token of `0600`.
///
/// Expected behavior:
/// - the link to the directory of `0777` is refused `data_unusable`, its note, asserted
///   whole, that the directory lets group or others write to it;
/// - the link to the directory of `0700` starts with the kept token;
/// - every entry of each folder is as it was before the start.
#[test]
fn a_link_at_data_is_held_by_what_it_names() -> Result<(), Failed> {
    let shared = fresh("serve-linked-shared")?;
    fs::create_dir_all(shared.join("named"))?;
    mode(&shared.join("named"), 0o777)?;
    symlink(shared.join("named"), shared.join("data"))?;
    let before = state(&shared)?;
    let (status, line, err) = started(&shared.join("data"))?;
    assert_eq!(
        (status, &line["error"]["reason"]),
        (1, &json!("data_unusable"))
    );
    assert_eq!(
        err,
        "note: `munus serve` did not start: the data directory lets group or others write to it, so another user could put a `token` there: this user must own it, and no other user be able to write to it, as with the mode 0700.\n"
    );
    assert_eq!(state(&shared)?, before);

    let closed = fresh("serve-linked-closed")?;
    fs::create_dir_all(closed.join("named"))?;
    file(&closed.join("named/token"), &format!("{KEPT}\n"), 0o600)?;
    mode(&closed.join("named"), 0o700)?;
    symlink(closed.join("named"), closed.join("data"))?;
    let before = state(&closed)?;
    let (status, line, _) = started(&closed.join("data"))?;
    assert_eq!(
        (status, &line["result"]["serve"]["token"]),
        (0, &json!(KEPT))
    );
    assert_eq!(state(&closed)?, before);
    Ok(())
}

/// A kept token of `0600` in a directory of `0755` is served, and left as it is.
///
/// Scenario: a directory of the test's own of the mode `0755`, which group and others may
/// enter and not write, holding a token of `0600`, given as `--data` to `serve`.
///
/// Expected behavior:
/// - the start succeeds with the kept token;
/// - the directory and the file keep their modes and the file its text.
#[test]
fn a_kept_token_of_0600_in_a_directory_of_0755_is_served() -> Result<(), Failed> {
    let folder = fresh("serve-served")?;
    fs::create_dir_all(folder.join("data"))?;
    mode(&folder, 0o755)?;
    mode(&folder.join("data"), 0o755)?;
    file(&folder.join("data/token"), &format!("{KEPT}\n"), 0o600)?;
    let before = state(&folder)?;
    let (status, line, _) = started(&folder.join("data"))?;
    assert_eq!(
        (status, &line["result"]["serve"]["token"]),
        (0, &json!(KEPT))
    );
    assert_eq!(state(&folder)?, before);
    Ok(())
}

/// A kept token that its own user cannot read is refused about the file, and left as it is.
///
/// Scenario: a directory of the test's own of `0700`, given to `serve` through the outermost
/// writer, whose file `token` is the user's own, holds a token and grants nobody reading: of the
/// mode `0200`, then of `0000`. The tests are not run as root, which reads any file.
///
/// Expected behavior:
/// - each start refuses `data_unusable`, exit class 1;
/// - its note, asserted whole, says that this user cannot read the file, and to make it `0600`
///   or remove it, and says nothing of another directory;
/// - the directory holds that file alone, of the same mode and text.
#[test]
fn a_kept_token_its_own_user_cannot_read_is_refused_about_the_file_and_left_as_it_is()
-> Result<(), Failed> {
    for bits in [0o200, 0o000] {
        let data = fresh(&format!("serve-unreadable-{bits:o}"))?;
        fs::create_dir_all(&data)?;
        mode(&data, 0o700)?;
        file(&data.join("token"), &format!("{KEPT}\n"), bits)?;

        let (status, line, err) = started(&data)?;

        let after = fs::metadata(data.join("token"))?.permissions().mode() & 0o777;
        mode(&data.join("token"), 0o600)?;
        assert_eq!(
            (status, &line["error"]["reason"]),
            (1, &json!("data_unusable")),
            "{bits:o}"
        );
        assert_eq!(
            err,
            "note: `munus serve` did not start: this user cannot read the data directory's file `token`: make it 0600, or remove it.\n",
            "{bits:o}"
        );
        assert_eq!(after, bits);
        assert_eq!(
            state(&data)?,
            [format!("token file 600 {:?}", format!("{KEPT}\n"))],
            "{bits:o}"
        );
    }
    Ok(())
}

/// A directory its user can write and not read gives the token it keeps, and is refused where it
/// keeps none.
///
/// Scenario: two directories of the test's own of the mode `0300`, given to `serve` through the
/// outermost writer: one empty, and one that keeps a token of `0600`. The tests are not run as
/// root, which reads any directory.
///
/// Expected behavior:
/// - on the empty one, the start refuses `data_unusable`, and its note, asserted whole, says
///   that a file could not be kept there and to let this user read it; the directory is left
///   empty, and once this user may read it, the start makes a token there;
/// - on the other, the start gives the kept token, and the directory holds it alone.
#[test]
fn a_directory_its_user_can_write_and_not_read_gives_its_token_and_is_refused_where_it_has_none()
-> Result<(), Failed> {
    let (empty, kept) = (
        fresh("serve-unlisted-empty")?,
        fresh("serve-unlisted-kept")?,
    );
    for data in [&empty, &kept] {
        fs::create_dir_all(data)?;
    }
    file(&kept.join("token"), &format!("{KEPT}\n"), 0o600)?;
    for data in [&empty, &kept] {
        mode(data, 0o300)?;
    }

    let (none, one) = (started(&empty), started(&kept));

    // Read again before anything is asserted, so that the next run can remove them.
    for data in [&empty, &kept] {
        mode(data, 0o700)?;
    }
    let left = state(&empty);
    let mended = started(&empty)?;
    let (status, line, err) = none?;
    assert_eq!(
        (status, &line["error"]["reason"]),
        (1, &json!("data_unusable"))
    );
    assert_eq!(
        err,
        "note: `munus serve` did not start: a file could not be kept in the data directory: this user must be able to search its path, which must lead to a directory that this user owns and can read, write and search, or hold nothing, where this user can make one, on a volume that takes writes and hard links.\n"
    );
    assert_eq!(left?, Vec::<String>::new());
    assert_eq!(mended.0, 0, "{}", mended.2);
    let (status, line, _) = one?;
    assert_eq!(
        (status, &line["result"]["serve"]["token"]),
        (0, &json!(KEPT))
    );
    assert_eq!(
        state(&kept)?,
        [format!("token file 600 {:?}", format!("{KEPT}\n"))]
    );
    Ok(())
}

/// Keeping a token never writes through a file or a link at its path.
///
/// Scenario: a folder of the test's own, of the mode `0700`; a token kept at three paths of
/// it: one that holds a file of the text `notes`; one that holds a link to a file that does
/// not exist; and one where nothing is.
///
/// Expected behavior:
/// - at the file, the keep fails with `Unkept::Taken`, and the file still holds `notes`;
/// - at the link, the keep fails with `Unkept::Taken`, and the file it names is not made;
/// - where nothing is, the keep makes a file of the mode `0600` that holds the token and a
///   newline;
/// - the folder then holds those three paths and no draft.
#[test]
fn keeping_a_token_never_writes_through_a_file_or_a_link_at_its_path() -> Result<(), Failed> {
    let folder = fresh("serve-keep")?;
    fs::create_dir_all(&folder)?;
    mode(&folder, 0o700)?;
    let token = Token::read(KEPT).ok_or("a token")?;
    file(&folder.join("present"), "notes", 0o600)?;
    symlink("absent", folder.join("dangling"))?;
    assert_eq!(
        token.keep(&folder.join("present")),
        Err(Error::Kept(Unkept::Taken))
    );
    assert_eq!(fs::read_to_string(folder.join("present"))?, "notes");
    assert_eq!(
        token.keep(&folder.join("dangling")),
        Err(Error::Kept(Unkept::Taken))
    );
    assert!(!folder.join("absent").exists());
    token.keep(&folder.join("made"))?;
    let made = fs::metadata(folder.join("made"))?.permissions().mode() & 0o777;
    assert_eq!(
        (fs::read_to_string(folder.join("made"))?, made),
        (format!("{KEPT}\n"), 0o600)
    );
    let left: Vec<String> = state(&folder)?
        .iter()
        .filter_map(|entry| entry.split_whitespace().next().map(str::to_owned))
        .collect();
    assert_eq!(left, ["dangling", "made", "present"]);
    Ok(())
}

/// A made token carries its full 128 bits: two tokens differ in each half of their digits.
///
/// Scenario: two tokens made one after the other, each from 16 bytes the system draws; each
/// half of a token's 32 digits is 64 bits, which two draws give alike once in 2^64.
///
/// Expected behavior:
/// - each token is `dev_` and 32 digits, 36 characters;
/// - their first 16 digits differ, and so do their last 16.
#[test]
fn a_made_token_carries_its_full_128_bits() -> Result<(), Failed> {
    let (one, two) = (Token::made()?, Token::made()?);
    let half = |token: &Token, at: usize| {
        token
            .as_str()
            .chars()
            .skip(4 + at)
            .take(16)
            .collect::<String>()
    };
    assert_eq!((one.as_str().len(), two.as_str().len()), (36, 36));
    assert_ne!(half(&one, 0), half(&two, 0));
    assert_ne!(half(&one, 16), half(&two, 16));
    Ok(())
}

/// `--data` takes a directory past 128 characters, up to the 4,096 of a directory's name,
/// and refuses one past that, naming that bound, not a word's bound of 128.
///
/// Scenario: a directory of the test's own whose path is longer than 128 characters, given
/// as `--data` to `serve`; and a `--data` of 4,097 characters.
///
/// Expected behavior:
/// - the long directory is served, its storage `directory`, its token kept in it;
/// - the word of 4,097 characters is refused `invalid_usage`, before the leaf runs, its
///   `characters` 4096.
#[test]
fn data_takes_a_directory_past_128_characters_and_refuses_one_past_a_directory_s_bound()
-> Result<(), Failed> {
    let folder = fresh("serve-long")?;
    let long = folder.join("d".repeat(140));
    let data = long
        .to_str()
        .ok_or("a path of the build's folder in UTF-8")?;
    assert!(data.chars().count() > 128, "{data}");
    let served = answered(&["serve", "--data", data])?;
    assert_eq!(served["result"]["serve"]["storage"], "directory");
    assert!(long.join("token").is_file());
    let past = "d".repeat(munus_cli::bound::DIRECTORY + 1);
    let refused = answered(&["serve", "--data", &past])?;
    assert_eq!(refused["error"]["reason"], "invalid_usage");
    assert_eq!(refused["error"]["details"]["characters"], "4096");
    Ok(())
}
