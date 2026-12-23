// SPDX-License-Identifier: Apache-2.0
//! The leaf `backup`: a copy of the store that a server keeps, in its data directory or on
//! Postgres, written to a new file at `--to`. It reads the settings as `munus serve` does, from
//! the same options, file and variables (`crate::serve::settled`), so it copies the store that a server
//! on the same settings opens; of the files they name, it holds readable the password's alone, as
//! `migrate` does.
//!
//! The copy is the store's own backup, which the program's composition takes
//! (`crate::serve::Backing::backup`): one read transaction's copy, taken beside any server that serves
//! the store, which writes nothing there. It is never the anchor. A store in memory is its
//! process's own, so there is nothing to copy without `--data`.
//!
//! A `--to` in the data directory, or under it, is refused before anything is read, as an
//! option's value outside what it takes: a copy there could be taken for the store's own file or
//! its log at the next start.
//!
//! The copy is written to a draft beside `--to`, under a name drawn at random and with the mode
//! `0600`, flushed, and then linked at `--to`, which fails where anything is there: so a backup
//! never writes over a file, and `--to` holds a whole copy or nothing, whatever stops the run.
//! The draft's name is removed on every path but a kill, or the leaf's time limit, which can
//! leave a draft beside `--to` and nothing at it. The result says the copy's length and its
//! SHA-256 digest, taken as it was written, and the head of each space the copy holds.

use std::io::{self, Write};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Outcome, Path as LeafPath, Reason, Refusal, Text};

use super::Storage;
use crate::bound::DIRECTORY;
use crate::command::{Ran, digits, drawn, options_alone};
use crate::serve::settings::{Reading, Settings};
use crate::serve::{Backed, Files as _, Stored, SystemFiles, parameters, settled};
use crate::{Command, Error, Tree, Uncopied, answer};

/// The leaf's path.
const PATH: &str = "backup";

/// The longest it takes, in seconds: the store read and its copy written.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(300) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// The options of `serve` that it takes: those that say where the store is kept.
const KEPT: [&str; 3] = ["config", "mode", "data"];

/// The reasons it is refused with for what the store holds, or what its database refuses, which
/// the leaf lists and states no line for: no line that `cli::run` runs reaches a store, since the
/// tree's world holds no composition of the program's to copy one.
const UNPROVOKED: [Reason; 5] = [
    Reason::StoreUnopened,
    Reason::StoreUntrusted,
    Reason::SchemaUnmigrated,
    Reason::DatabaseRefused,
    Reason::StoreAhead,
];

/// Returns the leaf `backup`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        LeafPath::new(PATH)?,
        Text::new(
            "Copies the store that a server keeps, in `--data` or on Postgres, to a new file at `--to`, beside any server that serves it; never writes over a file.",
        )?,
        Text::new(&format!(
            "munus {PATH} --to <to> [--config <config>] [--mode <mode>] [--data <data>]"
        ))?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(options())?;
    leaf.result = serde_json::from_value(result())?;
    leaf.examples
        .push(Text::new("munus backup --data data --to ledger.copy")?);
    let refusing = [
        (Reason::MissingOption, "munus backup --to ledger.copy"),
        (
            Reason::CopyUnwritten,
            "munus backup --data data --to seats.txt",
        ),
        (
            Reason::SettingsRefused,
            "munus backup --to ledger.copy --mode production",
        ),
        (
            Reason::UnknownOption,
            "munus backup --to ledger.copy --port 7117",
        ),
        (
            Reason::InvalidValue,
            "munus backup --to ledger.copy --mode staging",
        ),
        (Reason::InvalidUsage, "munus backup --to ledger.copy now"),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of its options: `serve`'s that say where the store is kept, and `--to`.
fn options() -> Value {
    let mut options = parameters();
    if let Some(properties) = options.get_mut("properties").and_then(Value::as_object_mut) {
        properties.retain(|name, _| KEPT.contains(&name.as_str()));
        properties.insert(
            "to".to_owned(),
            json!({
                "description": "Where the copy is written: a path where nothing is, outside the data directory, which the backup makes.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            }),
        );
    }
    if let Some(object) = options.as_object_mut() {
        object.insert("required".to_owned(), json!(["to"]));
    }
    options
}

/// Returns the schema of the leaf's result: where the store is kept, where the copy is, its
/// length and digest, and the head of each space it holds.
fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "backup": {
                "type": "object",
                "properties": {
                    "storage": { "enum": ["directory", "postgres"] },
                    "to": { "type": "string", "minLength": 1 },
                    "bytes": { "type": "integer", "minimum": 0 },
                    "sha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" },
                    "heads": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "space": { "type": "string", "minLength": 1 },
                                "generation": { "type": "integer", "minimum": 1 },
                                "revision": { "type": "integer", "minimum": 1 }
                            },
                            "required": ["space", "generation", "revision"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["storage", "to", "bytes", "sha256", "heads"],
                "additionalProperties": false
            }
        },
        "required": ["backup"],
        "additionalProperties": false
    })
}

/// Reads and checks the settings as `migrate` does, and copies the store they name to `--to`.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    match settled(tree.world(), &args, Reading::Migrating) {
        Ok(settings) => copied(tree, args, &settings),
        Err(refusal) => answer::helped(PATH, Some(args), *refusal),
    }
}

/// Copies the store that `settings`, which their check passed, name to the path `args` give;
/// refused where the store is in memory, or where something is at the path already.
fn copied(tree: &Tree, args: Map<String, Value>, settings: &Settings) -> Ran {
    let storage = Storage::of(settings)?;
    let (stored, data) = match &storage {
        Storage::Memory => {
            let refusal = Refusal::missing_option(&Text::new("--data")?);
            return answer::helped(PATH, Some(args), refusal);
        }
        Storage::Directory(directory) => (Stored::Directory(directory), directory),
        Storage::Postgres(postgres) => (Stored::Postgres(postgres), &postgres.data),
    };
    let given = args.get("to").and_then(Value::as_str).ok_or(Error::Json)?;
    let to = tree.world().resolved(Path::new(given));
    if within(&to, &tree.world().resolved(data)) {
        let expected = format!("a path outside the data directory `{}`", data.display());
        let refusal = Refusal::invalid_value(
            &Text::new("--to")?,
            &Text::new(given)?,
            &Text::new(&expected)?,
        );
        return answer::helped(PATH, Some(args), refusal);
    }
    // Looked at first, so that a copy is not read whole only to be refused; the link holds it
    // all the same, where something comes there as the copy is written.
    if std::fs::symlink_metadata(&to).is_ok() {
        return refused(args, Error::Uncopied(Some(Uncopied::Exists)));
    }
    let server = tree.world().server().ok_or(Error::Uncopied(None))?;
    let written = Draft::made(tree, &to).and_then(|mut draft| {
        let backed = server
            .backup(stored, &mut draft.counted)
            .map_err(|error| draft.counted.met().unwrap_or(error))?;
        draft.linked(&to)?;
        let hash = std::mem::replace(&mut draft.counted.hash, hmac_sha256::Hash::new());
        Ok((backed, draft.counted.bytes, hash))
    });
    match written {
        Ok((backed, bytes, hash)) => {
            let copy = Copy {
                to: given,
                bytes,
                sha256: digits(&hash.finalize()),
            };
            let result = json!({ "backup": said(&storage, &copy, backed) });
            Ok((Outcome::Result { args, result }, Vec::new()))
        }
        Err(error) => refused(args, error),
    }
}

/// Returns what the leaf answers for `error`: its refusal, with the leaf's help, or the fault.
fn refused(args: Map<String, Value>, error: Error) -> Ran {
    match error.clone().refusal() {
        Some(refusal) => answer::helped(PATH, Some(args), refusal),
        None => Err(error),
    }
}

/// A copy written whole: its path as the line gave it, its length and its SHA-256 digest.
struct Copy<'a> {
    /// The copy's path, as the line gave it.
    to: &'a str,
    /// How many bytes it holds.
    bytes: u64,
    /// Its SHA-256 digest, in lower-case hexadecimal digits.
    sha256: String,
}

/// Returns what the leaf says of `copy`, a copy of `storage` that holds `backed`.
fn said(storage: &Storage, copy: &Copy<'_>, backed: Backed) -> Value {
    let heads: Vec<Value> = (backed.heads.into_iter())
        .map(|head| {
            json!({ "space": head.space, "generation": head.generation, "revision": head.revision })
        })
        .collect();
    json!({
        "storage": storage.name(),
        "to": copy.to,
        "bytes": copy.bytes,
        "sha256": copy.sha256,
        "heads": heads
    })
}

/// Returns the refusal of a step of writing the copy that the system failed: `full` where it said
/// the volume or the quota has no room, `unwritable` otherwise.
fn unwritten(failed: &io::Error) -> Error {
    let full = matches!(
        failed.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    );
    Error::Uncopied(Some(if full {
        Uncopied::Full
    } else {
        Uncopied::Unwritable
    }))
}

/// The copy as it is written: the draft's file, how many bytes it holds, their digest, and the
/// first failure of the system's that a write met.
struct Counted<W = std::fs::File> {
    /// The draft's file.
    file: W,
    /// How many bytes were written.
    bytes: u64,
    /// The digest of the bytes written, in their order.
    hash: hmac_sha256::Hash,
    /// The first failure a write met, which the store's backup answers as its own.
    failed: Option<io::ErrorKind>,
}

impl<W> Counted<W> {
    /// Returns the refusal of the first write that failed, none where every write went through.
    fn met(&self) -> Option<Error> {
        self.failed.map(|kind| unwritten(&kind.into()))
    }
}

impl<W: Write> Write for Counted<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.file.write(bytes) {
            Ok(written) => {
                let taken = bytes.get(..written).unwrap_or_default();
                self.hash.update(taken);
                self.bytes = self.bytes.saturating_add(written as u64);
                Ok(written)
            }
            Err(failed) => {
                self.failed.get_or_insert(failed.kind());
                Err(failed)
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// A file of the backup's own beside the copy's path, that the copy is written to before it is
/// linked there: under a name drawn at random, so that no two backups share one. Its name is
/// removed when it is dropped, whatever came of it.
struct Draft {
    /// The draft's path.
    path: PathBuf,
    /// The draft's file, as it is written.
    counted: Counted,
}

impl Draft {
    /// Returns a draft made beside `to` with the mode `0600`, its name drawn from `tree`'s world.
    ///
    /// # Errors
    ///
    /// [`Error::Uncopied`] where the system makes no file there, and [`Error::Random`] where its
    /// name cannot be drawn.
    fn made(tree: &Tree, to: &Path) -> Result<Self, Error> {
        let name = to
            .file_name()
            .ok_or(Error::Uncopied(Some(Uncopied::Exists)))?;
        let path = beside(to).join(format!(
            ".{}.draft.{}",
            name.to_string_lossy(),
            digits(&drawn::<8>(tree.world().random())?)
        ));
        let file = SystemFiles
            .make_draft(&path)
            .map_err(|failed| unwritten(&failed))?;
        let counted = Counted {
            file,
            bytes: 0,
            hash: hmac_sha256::Hash::new(),
            failed: None,
        };
        Ok(Self { path, counted })
    }

    /// Links the draft, written whole and flushed, at `to`, which then holds the copy, and has
    /// the directory flushed.
    ///
    /// # Errors
    ///
    /// [`Error::Uncopied`] with [`Uncopied::Exists`] where anything is at `to`, which is left as
    /// it is; and as [`unwritten`] gives it where a step fails otherwise.
    fn linked(&self, to: &Path) -> Result<(), Error> {
        self.counted
            .file
            .sync_all()
            .map_err(|failed| unwritten(&failed))?;
        let directory = SystemFiles
            .open_directory(beside(to))
            .map_err(|failed| unwritten(&failed))?;
        SystemFiles.link(&self.path, to).map_err(|failed| {
            if failed.kind() == io::ErrorKind::AlreadyExists {
                Error::Uncopied(Some(Uncopied::Exists))
            } else {
                unwritten(&failed)
            }
        })?;
        SystemFiles
            .flush(&directory)
            .map_err(|failed| unwritten(&failed))
    }
}

impl Drop for Draft {
    /// Removes the draft's name; a copy linked from it keeps its own.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Returns whether `to` is in the data directory `data`, or under it, its links followed: where
/// the store keeps its file and its log, which a copy named there could be taken for. Neither
/// directory is read where it is missing: no store, or no copy, is then there.
fn within(to: &Path, data: &Path) -> bool {
    match (beside(to).canonicalize(), data.canonicalize()) {
        (Ok(holds), Ok(data)) => holds.starts_with(data),
        _ => false,
    }
}

#[cfg(test)]
mod tests;

/// Returns the directory that holds `to`: its parent, or the working directory where it names
/// none.
fn beside(to: &Path) -> &Path {
    match to.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        Some(_) | None => Path::new("."),
    }
}
