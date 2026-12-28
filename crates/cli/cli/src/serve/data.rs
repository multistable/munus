// SPDX-License-Identifier: Apache-2.0
//! The data directory: where a start that keeps what it serves keeps its
//! development token, in the file [`FILE`], so that a restart on the same
//! directory gives the same token.
//!
//! A directory the start makes is made with the mode `0700`. A token is
//! written to a draft, a file of the start's own beside `token` with the mode
//! `0600`, and only then linked at `token`, which fails where anything is;
//! the draft's name is then removed. So a start finds `token` missing or
//! whole: two starts that race on one directory keep one token, the one
//! linked first, which the other reads, and a start killed at any step leaves
//! at most a draft, which no start reads. Against a loss of power, the start
//! asks the system to flush the draft before it links it, and the directory,
//! which holds the token's name, after.
//!
//! Every step of keeping a token that fails is one refusal, which names no
//! cause: volumes fail at different steps for one reason, as one with no hard
//! links does, and it says what every step needs: a path this user can search,
//! to a directory this user owns and can read, write and search, or to a place
//! where this user can make one, on a volume that takes writes and hard links.
//! Only a volume that says it is full has words of its own. A start makes its
//! draft even where a token is kept, to know its user, so a directory that it
//! cannot write is refused then too. One that it can write and not read gives
//! the token it keeps, and is refused where it keeps none, since a directory
//! is opened to be flushed.
//!
//! On Unix, as a database refuses a data directory it does not own or that
//! others may enter, and a shell's keys refuse a file others could replace, a
//! start refuses a directory that group or others may write, or that another
//! user owns, since either can put a token there; and it reuses a kept token
//! only from a regular file of its own user that is no link and grants
//! nothing to group or others. Its user is the owner of its draft, the user
//! the system gives the files it makes, read so because `std` gives no
//! process's user id.
//!
//! In development the token guards against other local users who are not
//! root, and three things are not read: access control lists; the directories
//! above the data directory; and whether the volume is mounted with its
//! ownership ignored, as macOS mounts removable ones, where every file is
//! given as the reader's own.
//!
//! A refusal leaves what the directory held as it was, and removes its draft;
//! a directory that the start made stays. Where the flush of the directory is
//! what failed, the token stays too, whole, since another start may have read
//! it, and the next start gives it.

mod address;

pub use address::Address;
pub(crate) use address::{Settled, settled};

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use super::look::{self, Look};
use super::{Files, SystemFiles, Token};
use crate::command::{SystemRandom, digits, drawn};
use crate::{Error, Unkept};

/// The file of the data directory that keeps the token.
pub const FILE: &str = crate::error::TOKEN;

/// The file of the data directory that orders the starts on it where a call is known by an
/// issuer's token, and no development token is kept: it holds nothing.
pub const LOCK: &str = crate::error::LOCK;

/// Makes `directory` where it is missing, and the file [`LOCK`] in it, empty, with the mode `0600`,
/// where it is missing; a start known by issuers' tokens locks that file in place of a token's,
/// so that it keeps no credential, and the file names what it is for.
///
/// # Errors
///
/// [`Error::Locked`], for what [`Token::kept`] gives [`Error::Kept`]: the directory is none, lets
/// group or others write to it, or is another user's; a step failed, or the volume is full; or
/// [`LOCK`] is a link, no regular file, another user's, open to group or others, or unreadable to
/// this user. [`Error::Random`] when a draft's name cannot be drawn.
pub fn locked(directory: &Path) -> Result<(), Error> {
    lock_kept(directory).map_err(|error| {
        if let Error::Kept(why) = error {
            Error::Locked(why)
        } else {
            error
        }
    })
}

/// Makes the directory and its lock as [`locked`] does, a refusal of either in the form the steps
/// it shares with a token's give, [`Error::Kept`].
fn lock_kept(directory: &Path) -> Result<(), Error> {
    let files = &SystemFiles;
    let found = prepared(files, directory)?;
    look::closed(&found).map_err(Error::Kept)?;
    let draft = Draft::made(files, directory)?;
    let user = draft.owner()?;
    look::owned(&found, user).map_err(Error::Kept)?;
    let file = directory.join(LOCK);
    match fs::symlink_metadata(&file) {
        Ok(seen) => {
            let seen = Look::of(&seen, files.owner(&file, &seen));
            look::opened(&seen, user, || {
                let opened = File::open(&file).map_err(|_| Error::Kept(Unkept::Unreadable))?;
                let held = opened
                    .metadata()
                    .map_err(|_| Error::Kept(Unkept::Unreadable))?;
                let look = Look::of(&held, files.owner(&file, &held));
                Ok((opened, look))
            })
            .map(drop)
        }
        Err(lost) if lost.kind() == io::ErrorKind::NotFound => match draft.link(directory, &file) {
            Ok(()) | Err(Error::Kept(Unkept::Taken)) => Ok(()),
            Err(failed) => Err(failed),
        },
        Err(_) => Err(Error::Kept(Unkept::Unreadable)),
    }
}

impl Token {
    /// Returns the token kept in `directory`: the one its file [`FILE`] holds, or one made
    /// and kept there with the mode `0600` where nothing is at that path, the directory made
    /// with the mode `0700` where it is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with why: the directory is none, lets group or others write to it, or is
    /// another user's; a step of keeping a token there failed, or its volume is full; or the
    /// token's path holds a link, no regular file, another user's file, a file that grants group
    /// or others access, one that this user cannot read, or no token. [`Error::Random`] when a
    /// token or its draft's name cannot be drawn.
    pub fn kept(directory: &Path) -> Result<Self, Error> {
        Self::kept_through(&SystemFiles, directory)
    }

    /// Returns the token kept in `directory`, as [`Token::kept`] does, through `files`.
    ///
    /// # Errors
    ///
    /// As [`Token::kept`] fails.
    pub fn kept_through(files: &dyn Files, directory: &Path) -> Result<Self, Error> {
        placed(files, directory, Self::made)
    }

    /// Returns the token kept in `directory` for `user`, read with the checks a start makes of a
    /// kept one and never made: none where its file is missing, is a link, no regular file,
    /// another user's, open to group or others, unreadable to this user, or holds no token.
    #[must_use]
    pub fn read_kept(directory: &Path, user: u32) -> Option<Self> {
        Self::found(directory, user).ok().flatten()
    }

    /// Returns the token kept in `directory` for `user`, as [`Token::read_kept`] reads it; none
    /// where nothing is at its file's path.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with why, where something is there and [`Token::read_kept`] gives none.
    pub(crate) fn found(directory: &Path, user: u32) -> Result<Option<Self>, Error> {
        reused(&SystemFiles, &directory.join(FILE), user)
    }

    /// Keeps the token at `file` with the mode `0600`, whole from the moment it is there:
    /// written to a draft beside `file`, flushed, and linked at `file`, the one way a token is
    /// kept, which never writes through what is at `file`.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Taken`] when a file or a link, dangling or not, is
    /// already at `file`, which is left as it is; and as [`Token::kept`] fails where its
    /// directory keeps none.
    pub fn keep(&self, file: &Path) -> Result<(), Error> {
        let directory = match file.parent() {
            Some(above) if above.as_os_str().is_empty() => Path::new("."),
            Some(above) => above,
            None => return Err(Error::Kept(Unkept::Failed)),
        };
        Draft::made(&SystemFiles, directory)?.keep(self, directory, file)
    }
}

/// Returns the token kept in `directory`, or the one `make` makes, kept there where nothing is at
/// its path, as [`Token::kept_through`] says.
fn placed(
    files: &dyn Files,
    directory: &Path,
    make: impl FnOnce() -> Result<Token, Error>,
) -> Result<Token, Error> {
    let found = prepared(files, directory)?;
    look::closed(&found).map_err(Error::Kept)?;
    let mut draft = Draft::made(files, directory)?;
    let user = draft.owner()?;
    look::owned(&found, user).map_err(Error::Kept)?;
    let file = directory.join(FILE);
    if let Some(kept) = reused(files, &file, user)? {
        return Ok(kept);
    }
    let token = make()?;
    match draft.keep(&token, directory, &file) {
        Ok(()) => Ok(token),
        // Another start on the same directory kept its token first, whole: it is the one,
        // if it holds as a kept token must. Where nothing is there after all, the link
        // failed as any step does.
        Err(Error::Kept(Unkept::Taken)) => {
            reused(files, &file, user)?.ok_or(Error::Kept(Unkept::Failed))
        }
        Err(failed) => Err(failed),
    }
}

/// Makes `directory` where it is missing, and returns what is there once its links are followed.
fn prepared(files: &dyn Files, directory: &Path) -> Result<Look, Error> {
    let made = files.make_directory(directory);
    match fs::metadata(directory) {
        // What the directory is, its checks read: a path that holds a file could not be made a
        // directory, and is said there.
        Ok(found) => Ok(Look::of(&found, files.owner(directory, &found))),
        Err(lost) => Err(refused(&made.err().unwrap_or(lost))),
    }
}

/// Returns the fault of any step of keeping a token that failed with `failed`: that the volume is
/// full, where that is what the system said, or that the step failed, which names no cause.
fn refused(failed: &io::Error) -> Error {
    let full = matches!(
        failed.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    );
    Error::Kept(if full { Unkept::Full } else { Unkept::Failed })
}

/// Returns the token kept in `file`, none when nothing is at its path; or why it is not
/// reused: a link, dangling or not, no regular file, another user's file, a file that grants
/// group or others access, a file replaced between the look and the read, one that cannot be
/// read, or one that holds no token.
fn reused(files: &dyn Files, file: &Path, user: u32) -> Result<Option<Token>, Error> {
    let seen = match fs::symlink_metadata(file) {
        Ok(seen) => Look::of(&seen, files.owner(file, &seen)),
        Err(failed)
            if matches!(
                failed.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(_) => return Err(Error::Kept(Unkept::Unreadable)),
    };
    let mut opened = look::opened(&seen, user, || {
        let opened = File::open(file).map_err(|_| Error::Kept(Unkept::Unreadable))?;
        let held = opened
            .metadata()
            .map_err(|_| Error::Kept(Unkept::Unreadable))?;
        let look = Look::of(&held, files.owner(file, &held));
        Ok((opened, look))
    })?;
    let mut bytes = Vec::new();
    opened
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Kept(Unkept::Unreadable))?;
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| Token::read(text.trim_end_matches('\n')))
        .map(Some)
        .ok_or(Error::Kept(Unkept::Spoilt))
}

/// A file of the start's own in a directory, that a token is written to before it is linked at
/// its path: under a name that the start draws at random, so that no two starts share one. Its
/// name is removed when it is dropped, whatever came of it.
struct Draft<'f> {
    files: &'f dyn Files,
    path: PathBuf,
    file: File,
}

impl<'f> Draft<'f> {
    /// Returns a draft made in `directory` with the mode `0600`.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] as [`refused`] gives it when the file cannot be made, and
    /// [`Error::Random`] when its name cannot be drawn.
    fn made(files: &'f dyn Files, directory: &Path) -> Result<Self, Error> {
        let path = directory.join(format!(
            "{FILE}.draft.{}",
            digits(&drawn::<8>(&SystemRandom)?)
        ));
        let file = files.make_draft(&path).map_err(|failed| refused(&failed))?;
        Ok(Self { files, path, file })
    }

    /// Returns the user who owns the draft: the one the system gives the files that this
    /// process makes, which is its effective user.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] as [`refused`] gives it when the draft cannot be looked at.
    fn owner(&self) -> Result<u32, Error> {
        self.file
            .metadata()
            .map(|made| self.files.owner(&self.path, &made))
            .map_err(|failed| refused(&failed))
    }

    /// Keeps `token` at `file`, in `directory`: writes it to the draft, flushed, links it at
    /// `file`, which then holds it whole, and has the directory flushed.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Taken`] when a file or a link, dangling or not, is already
    /// at `file`, which is left as it is; and as [`refused`] gives it when any step fails
    /// otherwise.
    fn keep(&mut self, token: &Token, directory: &Path, file: &Path) -> Result<(), Error> {
        // Opened before the link, so that a directory this user can write and not read, which
        // could not be flushed, is refused with no token in it.
        let opened = self
            .files
            .open_directory(directory)
            .map_err(|failed| refused(&failed))?;
        self.files
            .write(&mut self.file, &format!("{}\n", token.as_str()))
            .map_err(|failed| refused(&failed))?;
        self.linked(&opened, file)
    }

    /// Links the draft, empty, at `file`, in `directory`, and has the directory flushed: the
    /// data directory's lock, which holds nothing.
    ///
    /// # Errors
    ///
    /// As [`Draft::keep`].
    fn link(&self, directory: &Path, file: &Path) -> Result<(), Error> {
        let opened = self
            .files
            .open_directory(directory)
            .map_err(|failed| refused(&failed))?;
        self.linked(&opened, file)
    }

    /// Links the draft at `file`, in the directory `opened`, which then holds it whole, and has
    /// the directory flushed.
    ///
    /// # Errors
    ///
    /// As [`Draft::keep`].
    fn linked(&self, opened: &File, file: &Path) -> Result<(), Error> {
        self.files.link(&self.path, file).map_err(|failed| {
            if failed.kind() == io::ErrorKind::AlreadyExists {
                Error::Kept(Unkept::Taken)
            } else {
                refused(&failed)
            }
        })?;
        self.files.flush(opened).map_err(|failed| refused(&failed))
    }
}

impl Drop for Draft<'_> {
    /// Removes the draft's name; a token linked from it keeps its own.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
