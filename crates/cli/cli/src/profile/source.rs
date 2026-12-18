// SPDX-License-Identifier: Apache-2.0
//! Where a served munus's credential comes from, as a refusal and `munus config show` say it: the
//! variable that holds it, or the program that prints it; and never the word written where that
//! program goes, where it names none, as it may be the credential itself.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable that holds a served munus's credential itself, which nothing prints.
pub const TOKEN: &str = "MUNUS_TOKEN";

/// The profile's key that names the command that prints a credential.
pub const CREDENTIAL: &str = "credential";

/// The folders a program is looked for in by its name where `PATH` is unset, as the system does.
const FOLDERS: &str = "/usr/bin:/bin";

/// Where a served munus's credential comes from: `MUNUS_TOKEN`, or the profile's command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// `MUNUS_TOKEN`, set and not empty.
    Variable,
    /// The command the profile's `credential` names.
    Command {
        /// Its words: its program, then its arguments.
        words: Vec<String>,
        /// Whether its first word names a program: a file by its path, or by its name in a folder of
        /// `PATH`.
        found: bool,
        /// The profile's file, which names it.
        file: PathBuf,
    },
}

impl Source {
    /// Returns the command of `words`, which the profile's `file` names, its program looked for as
    /// the system does that starts it: by its path, or by its name in the folders of `path`, what
    /// `PATH` holds, or of [`FOLDERS`] where it is unset.
    pub(super) fn command(words: Vec<String>, path: Option<OsString>, file: PathBuf) -> Self {
        let found = words.first().is_some_and(|program| {
            if program.contains('/') {
                return Path::new(program).is_file();
            }
            let folders = path.unwrap_or_else(|| FOLDERS.into());
            std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
        });
        Self::Command { words, found, file }
    }

    /// Returns what it is shown as, in a refusal or by `config show`: `MUNUS_TOKEN`; the command's
    /// program; or the profile's key, [`CREDENTIAL`], where the command's first word names no
    /// program, as that word may be the credential itself, written there by mistake.
    #[must_use]
    pub fn shown(&self) -> &str {
        match self {
            Self::Variable => TOKEN,
            Self::Command {
                words, found: true, ..
            } => words.first().map_or(CREDENTIAL, String::as_str),
            Self::Command { found: false, .. } => CREDENTIAL,
        }
    }
}
