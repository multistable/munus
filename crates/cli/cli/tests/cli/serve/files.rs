// SPDX-License-Identifier: Apache-2.0
//! A start whose file system answers one call otherwise, on a real directory
//! whose other calls are the system's: what is another user's, which no test
//! can make without being root; a volume that fails a step, or is full, which
//! no test can mount everywhere; and what a start asks to be flushed, and
//! when. Whether `SystemFiles` then flushes anything, no test here can tell.

use std::cell::RefCell;
use std::fs::{self, File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use munus_cli::serve::{Files, SystemFiles, Token};
use munus_cli::{Colour, Error, Ran, Settings, Streams, SystemClock, Tree, Unkept};
use serde_json::{Map, Value, json};
use wire::Outcome;

use super::fresh;
use super::kept::{KEPT, file, mode, state};
use crate::planted::{Failed, planted, with};

/// What a start reads the owner of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    /// The data directory.
    Directory,
    /// The token's file.
    Token,
    /// The start's own draft.
    Draft,
}

/// A file system where what `others` names is another user's, and the rest the test's own.
struct Owned<'o> {
    others: &'o [Read],
}

impl Files for Owned<'_> {
    fn owner(&self, path: &Path, found: &Metadata) -> u32 {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let read = if name == "token" {
            Read::Token
        } else if name.starts_with("token.draft.") {
            Read::Draft
        } else {
            Read::Directory
        };
        found.uid() + u32::from(self.others.contains(&read))
    }
}

/// A start gives a kept token only where the directory and the token's file are its draft's
/// owner's.
///
/// Scenario: a directory of the test's own of `0700` that keeps a token of `0600`, given to a
/// start eight times: each time another user owns some of the directory, the token's file and
/// the start's draft, none of them first and all of them last. What varies is which.
///
/// Expected behavior:
/// - where all three are one user's, whoever it is, the start gives the kept token;
/// - where the directory is not the draft's owner's, it is refused `Unkept::Foreign`, the draft
///   being the odd one or the directory;
/// - where the token's file alone is not, it is refused `Unkept::Planted`;
/// - the directory is left as it was each time.
#[test]
fn a_start_gives_a_kept_token_only_where_the_directory_and_the_file_are_its_draft_s_owner_s()
-> Result<(), Failed> {
    use Read::{Directory, Draft, Token as Kept};
    let data = fresh("serve-owned")?;
    fs::create_dir_all(&data)?;
    mode(&data, 0o700)?;
    file(&data.join("token"), &format!("{KEPT}\n"), 0o600)?;
    let before = state(&data)?;
    let kept = Token::read(KEPT).ok_or("a token")?;
    for (others, gives) in [
        (&[] as &[Read], Ok(kept.clone())),
        (&[Directory], Err(Error::Kept(Unkept::Foreign))),
        (&[Kept], Err(Error::Kept(Unkept::Planted))),
        (&[Draft], Err(Error::Kept(Unkept::Foreign))),
        (&[Directory, Kept], Err(Error::Kept(Unkept::Foreign))),
        (&[Directory, Draft], Err(Error::Kept(Unkept::Planted))),
        (&[Kept, Draft], Err(Error::Kept(Unkept::Foreign))),
        (&[Directory, Kept, Draft], Ok(kept)),
    ] {
        assert_eq!(
            Token::kept_through(&Owned { others }, &data),
            gives,
            "{others:?}"
        );
        assert_eq!(state(&data)?, before, "{others:?}");
    }
    Ok(())
}

/// The program's file system gives the owner that the system keeps of each path.
///
/// Scenario: two paths that two users own where the tests are not run as root: the root of the
/// file system, which is root's, and a directory of the test's own.
///
/// Expected behavior:
/// - the root's owner is `0`;
/// - the directory's is the one its metadata says.
#[test]
fn the_program_s_file_system_gives_the_owner_of_each_path() -> Result<(), Failed> {
    let own = fresh("serve-owner")?;
    fs::create_dir_all(&own)?;
    let root = Path::new("/");

    assert_eq!(SystemFiles.owner(root, &fs::metadata(root)?), 0);
    let found = fs::metadata(&own)?;
    assert_eq!(SystemFiles.owner(&own, &found), found.uid());
    Ok(())
}

/// A start makes no token in a directory that is not its draft's owner's.
///
/// Scenario: an empty directory of the test's own of `0700`, given to a start twice: another
/// user owns the directory, then the start's draft.
///
/// Expected behavior:
/// - each start is refused `Unkept::Foreign`;
/// - the directory holds nothing after each.
#[test]
fn a_start_makes_no_token_in_a_directory_that_is_not_its_draft_s_owner_s() -> Result<(), Failed> {
    let data = fresh("serve-owned-empty")?;
    fs::create_dir_all(&data)?;
    mode(&data, 0o700)?;
    for other in [Read::Directory, Read::Draft] {
        assert_eq!(
            Token::kept_through(&Owned { others: &[other] }, &data),
            Err(Error::Kept(Unkept::Foreign)),
            "{other:?}"
        );
        assert_eq!(state(&data)?, Vec::<String>::new(), "{other:?}");
    }
    Ok(())
}

/// A step that a start takes to keep a token, in the order it takes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Making the directory.
    Directory,
    /// Making the draft.
    Draft,
    /// Opening the directory, to flush it later.
    Open,
    /// Writing the draft and flushing it.
    Write,
    /// Linking the draft at the token's path.
    Link,
    /// Flushing the directory.
    Flush,
}

/// What a directory holds once a start on it was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Left {
    /// There is no directory.
    Missing,
    /// The directory is empty.
    Empty,
    /// The token's file alone, whole, of the mode `0600`.
    Token,
    /// Anything else, entry by entry.
    Other(Vec<String>),
}

impl Left {
    /// Returns what `data` holds.
    fn at(data: &Path) -> Result<Self, Failed> {
        if !data.exists() {
            return Ok(Self::Missing);
        }
        let held = state(data)?;
        let text = fs::read_to_string(data.join("token")).unwrap_or_default();
        let whole = text.strip_suffix('\n').and_then(Token::read).is_some();
        if held.is_empty() {
            Ok(Self::Empty)
        } else if whole && held == [format!("token file 600 {text:?}")] {
            Ok(Self::Token)
        } else {
            Ok(Self::Other(held))
        }
    }
}

/// Every step, each with what a directory that was missing holds once the step has failed.
const STEPS: [(Step, Left); 6] = [
    (Step::Directory, Left::Missing),
    (Step::Draft, Left::Empty),
    (Step::Open, Left::Empty),
    (Step::Write, Left::Empty),
    (Step::Link, Left::Empty),
    (Step::Flush, Left::Token),
];

/// A file system that fails one step with an error, and whose other steps are the system's.
struct Failing {
    step: Step,
    error: fn() -> io::Error,
}

impl Failing {
    /// Returns the error of `step` where it is the one that fails.
    fn at(&self, step: Step) -> io::Result<()> {
        if step == self.step {
            Err((self.error)())
        } else {
            Ok(())
        }
    }
}

impl Files for Failing {
    fn make_directory(&self, directory: &Path) -> io::Result<()> {
        self.at(Step::Directory)?;
        SystemFiles.make_directory(directory)
    }

    fn make_draft(&self, draft: &Path) -> io::Result<File> {
        self.at(Step::Draft)?;
        SystemFiles.make_draft(draft)
    }

    fn open_directory(&self, directory: &Path) -> io::Result<File> {
        self.at(Step::Open)?;
        SystemFiles.open_directory(directory)
    }

    fn write(&self, draft: &mut File, line: &str) -> io::Result<()> {
        self.at(Step::Write)?;
        SystemFiles.write(draft, line)
    }

    fn link(&self, draft: &Path, token: &Path) -> io::Result<()> {
        self.at(Step::Link)?;
        SystemFiles.link(draft, token)
    }

    fn flush(&self, directory: &File) -> io::Result<()> {
        self.at(Step::Flush)?;
        SystemFiles.flush(directory)
    }
}

/// Any step of keeping a token that fails is one refusal, whatever the error.
///
/// Scenario: a directory of the test's own that does not exist, given to a start each of whose
/// six steps fails in turn, with each of ten errors that have nothing in common: the numbers 1,
/// 5, 13, 27, 30, 45 and 95, among them what systems say of no permission, a failed drive, a
/// file too large, a read-only volume and a call they do not have; and the kinds of a write that
/// wrote nothing, of what is not supported, and of a file that is already there, though none is.
/// What varies is the step and the error.
///
/// Expected behavior:
/// - each start is refused `Unkept::Failed`, a failed write no more as a full volume than any
///   other;
/// - its note, asserted whole, says that a file could not be kept in the data directory, what
///   every step needs of the directory and its volume, and no cause;
/// - the directory is missing where it could not be made, holds the token whole where its flush
///   is what failed, and is empty otherwise, with no draft.
#[test]
fn any_step_of_keeping_a_token_that_fails_is_one_refusal_whatever_the_error() -> Result<(), Failed>
{
    let errors: [fn() -> io::Error; 10] = [
        || io::Error::from_raw_os_error(1),
        || io::Error::from_raw_os_error(5),
        || io::Error::from_raw_os_error(13),
        || io::Error::from_raw_os_error(27),
        || io::Error::from_raw_os_error(30),
        || io::Error::from_raw_os_error(45),
        || io::Error::from_raw_os_error(95),
        || io::ErrorKind::WriteZero.into(),
        || io::ErrorKind::Unsupported.into(),
        || io::ErrorKind::AlreadyExists.into(),
    ];
    for (step, left) in STEPS {
        for error in errors {
            let data = fresh("serve-failed")?;
            let gave = Token::kept_through(&Failing { step, error }, &data);
            assert_eq!(
                (gave, Left::at(&data)?),
                (Err(Error::Kept(Unkept::Failed)), left.clone()),
                "{step:?}: {:?}",
                error()
            );
        }
    }
    assert_eq!(
        Error::Kept(Unkept::Failed).to_string(),
        "a file could not be kept in the data directory: this user must be able to search its path, which must lead to a directory that this user owns and can read, write and search, or hold nothing, where this user can make one, on a volume that takes writes and hard links"
    );
    Ok(())
}

/// A full volume is refused as full at whatever step the system says so.
///
/// Scenario: a directory of the test's own that does not exist, given to a start each of whose
/// six steps fails in turn, because the volume has no room left (the error 28, `ENOSPC`) or the
/// user's quota on it has none. What varies is the step and the error.
///
/// Expected behavior:
/// - each start is refused `Unkept::Full`, whose note, asserted whole, says that the volume or
///   the quota is full, and to free space or name a directory on another volume;
/// - the directory is missing where it could not be made, holds the token whole where its flush
///   is what failed, and is empty otherwise, with no draft.
#[test]
fn a_full_volume_is_refused_as_full_at_whatever_step_it_says_so() -> Result<(), Failed> {
    let errors: [fn() -> io::Error; 2] = [
        || io::Error::from_raw_os_error(28),
        || io::ErrorKind::QuotaExceeded.into(),
    ];
    for (step, left) in STEPS {
        for error in errors {
            let data = fresh("serve-full")?;
            let gave = Token::kept_through(&Failing { step, error }, &data);
            assert_eq!(
                (gave, Left::at(&data)?),
                (Err(Error::Kept(Unkept::Full)), left.clone()),
                "{step:?}"
            );
        }
    }
    assert_eq!(
        Error::Kept(Unkept::Full).to_string(),
        "the data directory's volume is full, or this user's quota on it is: free space there, or, where the store is a directory, name with `--data` a directory on another volume"
    );
    Ok(())
}

/// Keeps a token, as a start's run does, in the directory `serve-full-run` of the test's own,
/// through a file system whose volume is full when the draft is made.
fn kept_on_a_full_volume(_: &Tree, args: Map<String, Value>) -> Ran {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("serve-full-run");
    let full = Failing {
        step: Step::Draft,
        error: || io::Error::from_raw_os_error(28),
    };
    Token::kept_through(&full, &data)?;
    let result = json!({});
    Ok((Outcome::Result { args, result }, Vec::new()))
}

/// A start whose volume is full is refused `volume_full` through the outermost writer, its fix
/// another volume or space freed there, and its note the leaf that was refused and what it met.
///
/// Scenario: the program's tree with one more leaf, `full`, whose run keeps a token as a start
/// does, through a file system whose volume has no room when the draft is made (`ENOSPC`); the
/// line `full`, run by the outermost writer, `cli::run`.
///
/// Expected behavior:
/// - it exits with the class 1;
/// - its line is, asserted whole, the refusal `volume_full` with the code `generic`, who can
///   clear it, `operator`, its message, no details, its fix, and one next action, `munus full --help`;
/// - its note, asserted whole, says that `munus full`, the leaf that kept the token, was refused,
///   since the volume or the quota is full, and the change.
#[test]
fn a_start_whose_volume_is_full_is_refused_volume_full_through_the_writer() -> Result<(), Failed> {
    fresh("serve-full-run")?;
    let tree = with(planted("full", kept_on_a_full_volume)?)?;
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let status = {
        let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
        let words = ["full".to_owned()];
        munus_cli::run(
            Ok(&tree),
            &words,
            &Settings::default(),
            &SystemClock,
            &mut streams,
        )
    };

    assert_eq!(status, 1);
    assert_eq!(
        serde_json::from_slice::<Value>(&out)?,
        json!({
            "ok": false,
            "command": "full",
            "args": {},
            "error": {
                "code": "generic",
                "reason": "volume_full",
                "answers": "operator",
                "message": "The volume that holds the data directory, or this user's quota on it, has no room left for what the start keeps there.",
                "details": {}
            },
            "fix": "Free space on the volume that holds the data directory, leaving the directory itself as it is, or start again with `--data` naming a directory on another volume.",
            "next_actions": [{ "command": "munus full --help", "description": "Show the form and the options that `full` takes" }]
        })
    );
    assert_eq!(
        String::from_utf8(err)?,
        "note: `munus full` was refused: the data directory's volume is full, or this user's quota on it is: free space there, or, where the store is a directory, name with `--data` a directory on another volume.\n"
    );
    Ok(())
}

/// A token left where the directory's flush failed is the one the next start gives.
///
/// Scenario: a directory of the test's own that does not exist, given to a start whose flush of
/// the directory fails, then to one through the system.
///
/// Expected behavior:
/// - the first start is refused;
/// - the second gives a token, and the directory holds what it held after the first.
#[test]
fn a_token_left_where_the_directory_s_flush_failed_is_the_one_the_next_start_gives()
-> Result<(), Failed> {
    let data = fresh("serve-unflushed")?;
    let files = Failing {
        step: Step::Flush,
        error: || io::Error::from_raw_os_error(5),
    };

    let refused = Token::kept_through(&files, &data);
    let left = state(&data)?;
    let token = Token::kept(&data)?;

    assert_eq!(refused, Err(Error::Kept(Unkept::Failed)));
    assert_eq!(
        left,
        [format!(
            "token file 600 {:?}",
            format!("{}\n", token.as_str())
        )]
    );
    assert_eq!(state(&data)?, left);
    Ok(())
}

/// A file system that notes each step of keeping a token, with the inode it is taken on.
#[derive(Default)]
struct Noted(RefCell<Vec<(Step, u64)>>);

impl Files for Noted {
    fn write(&self, draft: &mut File, line: &str) -> io::Result<()> {
        SystemFiles.write(draft, line)?;
        self.0
            .borrow_mut()
            .push((Step::Write, draft.metadata()?.ino()));
        Ok(())
    }

    fn link(&self, draft: &Path, token: &Path) -> io::Result<()> {
        SystemFiles.link(draft, token)?;
        self.0
            .borrow_mut()
            .push((Step::Link, fs::metadata(token)?.ino()));
        Ok(())
    }

    fn flush(&self, directory: &File) -> io::Result<()> {
        SystemFiles.flush(directory)?;
        self.0
            .borrow_mut()
            .push((Step::Flush, directory.metadata()?.ino()));
        Ok(())
    }
}

/// A start asks for its token to be flushed before it links it, and for the directory after.
///
/// Scenario: a directory of the test's own that does not exist, given to a start on a file
/// system that notes each step with the inode it is taken on.
///
/// Expected behavior:
/// - the steps are, asserted whole: the write and flush of the token's file, the link of that
///   file at `token`, and the flush of the directory that holds it.
#[test]
fn a_start_asks_for_its_token_to_be_flushed_before_it_links_it_and_the_directory_after()
-> Result<(), Failed> {
    let data = fresh("serve-flushed")?;
    let files = Noted::default();

    Token::kept_through(&files, &data)?;

    let token = fs::metadata(data.join("token"))?.ino();
    let directory = fs::metadata(&data)?.ino();
    assert_eq!(
        files.0.into_inner(),
        [
            (Step::Write, token),
            (Step::Link, token),
            (Step::Flush, directory)
        ]
    );
    Ok(())
}
