// SPDX-License-Identifier: Apache-2.0
//! The leaf `restore`: a copy that `munus backup` wrote put back in place of the store a server
//! keeps, in its data directory or on Postgres, beginning a new era. It reads the settings as `munus backup` does
//! (`crate::serve::settled`), so it restores the store that a server on the same settings opens.
//!
//! `--plan` says what the restore would do and the plan's digest; `--apply <digest>` makes the
//! plan again, and restores only where its digest is the one named. Nothing keeps a plan: the
//! digest covers the place, the copy's bytes and the store by its era and heads, which every act
//! moves (`wire::RestorePlan`), so an apply never puts a copy back over a store that moved since
//! its plan, or puts back another copy. The copy is read once, and the apply restores the bytes
//! it hashed.
//!
//! The anchor is brought up to the copy, made where none stands, and never lowered: the
//! composition does it (`crate::serve::Restoring`), with the port's restore, under the lock a
//! start of these settings takes, which the leaf makes where it is missing, as a start does. A
//! store on Postgres is named in the digest by the host, the port and the database that
//! `store.url` names, never by a user or a password; the composition reads and restores it through
//! `store.migrate_url`, and keeps its anchor in `store.data`.

mod said;
mod schema;

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use wire::{
    Digest, Effect, Leaf, Path as LeafPath, Reason, Refusal, RestoreHead, RestorePlace,
    RestorePlan, Text,
};

use super::{OPERATED, Storage, kept_options, refused};
use crate::bound::DIRECTORY;
use crate::bound::address::outlined;
use crate::command::{Ran, options_alone};
use crate::profile::told;
use crate::serve::settings::{Reading, Settings};
use crate::serve::{
    FILE, Head, LOCK, Planned, Postgres, Restore, Restored, Standing, Stored, Token, locked,
    settled,
};
use crate::{Command, Error, Tree, answer};
use said::{Said, Where};

/// The leaf's path.
const PATH: &str = "restore";

/// How many characters a digest holds: `sha256:` and 64 hexadecimal digits, which the line's own
/// check holds `--apply` to, against its schema, before the leaf reads its digits.
const DIGEST: usize = 71;

/// The leaf's form, as its template writes it.
const TEMPLATE: &str = "munus restore --from <from> [--config <config>] [--mode <mode>] [--data <data>] [--plan] [--apply <apply>]";

/// What a plan says to do before its apply.
const BEFORE_APPLY: &str = "Stop every server on this store before --apply: one left running does not serve what the restore puts back, and an act it takes after the plan may be lost.";

/// What a plan or an apply that takes values of the anchor from the copy says of them.
const UNKNOWN: &str = "The apply takes these values of the anchor from the copy, so what was given after the copy is not known: a revision, a bookmark, a token or an id given since may be given again here, and the generation tells the two apart only where the store was not itself restored after the copy was taken.";

/// What `store.url` takes where a restore puts a copy back on Postgres.
const NAMED: &str = "an address that names its host and its database, `postgresql://<user>@<host>:<port>/<database>`, its port a number where it names one: a restore names the database it replaces, and never takes it from the driver's defaults";

/// The reasons it is refused with for what the copy, the store or its anchor hold, or for a data
/// directory a start would refuse, or a database that refuses the store's reads or writes, which
/// the leaf lists and states no line for: no line that `cli::run` runs reaches a store or a file of
/// its own.
const UNPROVOKED: [Reason; 9] = [
    Reason::RestoreMoved,
    Reason::CopyUnfit,
    Reason::StoreUnrestored,
    Reason::StoreAhead,
    Reason::DataUnusable,
    Reason::VolumeFull,
    Reason::StoreUntrusted,
    Reason::SchemaUnmigrated,
    Reason::DatabaseRefused,
];

/// Returns the leaf `restore`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        LeafPath::new(PATH)?,
        Text::new(
            "Puts back a copy that `munus backup` wrote in place of the store a server keeps, beginning a new era, and brings the anchor up to it; `--plan` first, then `--apply`.",
        )?,
        Text::new(TEMPLATE)?,
        Effect::Destructive,
        OPERATED,
    );
    leaf.parameters = serde_json::from_value(options())?;
    leaf.result = serde_json::from_value(schema::result())?;
    for example in [
        "munus restore --data data --from kept.copy --plan",
        "munus restore --data data --from kept.copy --apply sha256:2fac2621b2b53b91aa085a832d97cb900e51bc3830120d7cce2e05c1a5ab5191",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::MissingOption, "munus restore --plan"),
        (Reason::InvalidUsage, "munus restore --from ledger.copy"),
        (
            Reason::SettingsRefused,
            "munus restore --from ledger.copy --plan --mode production",
        ),
        (
            Reason::UnknownOption,
            "munus restore --from ledger.copy --plan --port 7117",
        ),
        (
            Reason::InvalidValue,
            "munus restore --from ledger.copy --apply sha256:0f1e",
        ),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of its options: `serve`'s that say where the store is kept, `--from`,
/// `--plan` and `--apply`.
fn options() -> Value {
    let mut added = Map::new();
    added.insert(
        "from".to_owned(),
        json!({
            "description": "The copy to put back: a file that `munus backup` wrote, of a store of the same kind.",
            "type": "string",
            "minLength": 1,
            "maxLength": DIRECTORY
        }),
    );
    added.insert(
        "plan".to_owned(),
        json!({
            "description": "Say what the restore would do and the plan's digest; write nothing of the store's content or the anchor's.",
            "type": "boolean"
        }),
    );
    added.insert(
        "apply".to_owned(),
        json!({
            "description": "Restore, if a plan made now has this digest: the one `--plan` printed. `--apply <digest>` does it if a plan made at its check has that digest, putting back the bytes it hashed, read once. Where a word of the call passes 128 characters, the plan gives no apply line: its `digest` is in its result.",
            "type": "string",
            "minLength": DIGEST,
            "maxLength": DIGEST,
            "pattern": Digest::<RestorePlan>::PATTERN
        }),
    );
    kept_options(added, &["from"])
}

/// Takes exactly one of `--plan` and `--apply`, then reads and checks the settings as `backup`
/// does, and plans or applies the restore of the copy into the store they name.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let plan = args.get("plan").and_then(Value::as_bool) == Some(true);
    let apply = args.get("apply").and_then(Value::as_str).map(str::to_owned);
    if plan == apply.is_some() {
        return answer::helped(
            PATH,
            Some(args),
            Refusal::invalid_usage(&Text::new(TEMPLATE)?),
        );
    }
    let Ok(named) = apply.as_deref().map(Digest::<RestorePlan>::new).transpose() else {
        let expected = "the digest that `--plan` printed: `sha256:` and 64 hexadecimal digits";
        let refusal = Refusal::invalid_value(
            &Text::new("--apply")?,
            &Text::new(&crate::bound::cut(apply.as_deref().unwrap_or_default()))?,
            &Text::new(expected)?,
        );
        return answer::helped(PATH, Some(args), refusal);
    };
    let settings = match settled(tree.world(), &args, Reading::Migrating) {
        Ok(settings) => settings,
        Err(refusal) => return answer::helped(PATH, Some(args), *refusal),
    };
    let storage = Storage::of(&settings)?;
    let (data, at) = match kept(&settings, &storage)? {
        Ok(kept) => kept,
        Err(refusal) => return answer::helped(PATH, Some(args), refusal),
    };
    let directory = tree.world().resolved(data);
    // What a start would refuse of the directory is an error, so that the writer notes what it is.
    let lock = prepared(&settings, &directory)?;
    let Some(given) = args.get("from").and_then(Value::as_str).map(str::to_owned) else {
        return Err(Error::Json);
    };
    let bytes = match read_from(tree, &given)? {
        Ok(bytes) => bytes,
        Err(refusal) => return answer::helped(PATH, Some(args), refusal),
    };
    let resolved = resolved(&storage, &directory);
    let (place, stored, kept) = placed(resolved.as_ref(), at, data, &directory)?;
    let copy = Copied {
        given: &given,
        sha256: hmac_sha256::Hash::hash(&bytes),
        bytes: bytes.len() as u64,
    };
    let server = tree.world().server().ok_or(Error::Unrestored(None))?;
    let check = |planned: &Planned| {
        let made = planned_of(&place, &copy, planned.store.as_ref());
        named.as_ref().is_some_and(|named| {
            made.ok()
                .and_then(|plan| plan.digest().ok())
                .is_some_and(|digest| digest == *named)
        })
    };
    let asked = if named.is_some() {
        Restore::Apply(&check)
    } else {
        Restore::Plan
    };
    let said = Said {
        kept,
        place: &place,
        copy: &copy,
    };
    match server.restore(stored, &lock, &bytes, asked) {
        Ok(Restored::Planned(planned)) => said.planned(args, &planned),
        Ok(Restored::Moved(planned)) => {
            let now = planned_of(&place, &copy, planned.store.as_ref())?;
            let named = named.ok_or(Error::Json)?;
            answer::helped(PATH, Some(args), now.moved(&named)?)
        }
        Ok(Restored::Applied(put)) => said.applied(args, &put),
        Err(error) => refused(PATH, args, error),
    }
}

/// Returns the directory where `storage`, which `settings` name, keeps the store or its anchor, as
/// they name it, with where a store on Postgres is, as the address the restore opens names it:
/// `store.migrate_url` where the settings name one, else `store.url`; or the refusal of a store in
/// memory, `missing_option` `--data`, and of an address that does not name where its database is,
/// `invalid_setting` naming that setting, before anything is read.
///
/// # Errors
///
/// [`Error::Json`] where that address names a store on Postgres and does not read, which the
/// settings' check refuses first, so a fault of the program.
fn kept<'a>(
    settings: &Settings,
    storage: &'a Storage,
) -> Result<Result<(&'a Path, Option<At>), Refusal>, Error> {
    Ok(match storage {
        Storage::Memory => Err(Refusal::missing_option(&Text::new("--data")?)),
        Storage::Directory(directory) => Ok((directory.as_path(), None)),
        Storage::Postgres(postgres) => {
            let (setting, url) = match settings.text("store.migrate_url") {
                Some(url) => ("store.migrate_url", url),
                None => ("store.url", settings.text("store.url").ok_or(Error::Json)?),
            };
            let place = postgres_address::read(url)
                .map_err(|_| Error::Json)?
                .place();
            let port = place
                .port
                .as_deref()
                .map_or(Some(PORT), |port| port.parse().ok());
            match (place.host, port, place.database) {
                (Some(host), Some(port), Some(database)) => Ok((
                    postgres.data.as_path(),
                    Some(At {
                        host,
                        port,
                        database,
                    }),
                )),
                _ => Err(Refusal::invalid_setting(
                    &Text::new(setting)?,
                    &Text::new(&crate::bound::cut(
                        &outlined(url).unwrap_or_else(|| told(url)),
                    ))?,
                    &Text::new(NAMED)?,
                )),
            }
        }
    })
}

/// The port a store on Postgres is reached at where its address names none: the driver's own.
const PORT: u16 = 5432;

/// Where a store on Postgres is, as the address the restore opens names it: its first host, that
/// host's port, and the database.
struct At {
    /// The first host it names.
    host: String,
    /// The port it names for that host, else [`PORT`].
    port: u16,
    /// The database it names.
    database: String,
}

/// Returns the bytes of the copy at `given`, as the line names it, resolved in the world; or the
/// refusal `invalid_value` `--from` where it names no regular file this user may read.
///
/// # Errors
///
/// [`Error::Wire`] where `given` is no text, which the line's check refuses first.
fn read_from(tree: &Tree, given: &str) -> Result<Result<Vec<u8>, Refusal>, Error> {
    // A regular file once its links are followed, before a byte is read: a directory, a pipe or
    // a device is no copy, and a pipe or a device may never end.
    let from = tree.world().resolved(Path::new(given));
    let regular = std::fs::metadata(&from).is_ok_and(|kind| kind.is_file());
    Ok(match regular.then(|| std::fs::read(&from).ok()).flatten() {
        Some(bytes) => Ok(bytes),
        None => Err(Refusal::invalid_value(
            &Text::new("--from")?,
            &Text::new(given)?,
            &Text::new("a file that `munus backup` wrote, which this user may read")?,
        )),
    })
}

/// Returns the store on Postgres that `storage` names, its anchor's directory `directory`, as the
/// world resolves it; none for a store kept elsewhere.
fn resolved(storage: &Storage, directory: &Path) -> Option<Postgres> {
    match storage {
        Storage::Postgres(postgres) => Some(Postgres {
            data: directory.to_path_buf(),
            ..(**postgres).clone()
        }),
        Storage::Memory | Storage::Directory(_) => None,
    }
}

/// Returns where the copy is put back, as the plan's digest names it, the store as the composition
/// takes it, and where it is kept, as the result names it: on Postgres, at `at`, where `postgres`
/// is the store the settings name, its anchor's directory resolved; else in `directory`, the data
/// directory `data` resolved.
///
/// # Errors
///
/// [`Error::Wire`] where a name is no text, which the settings' check refuses first.
fn placed<'a>(
    postgres: Option<&'a Postgres>,
    at: Option<At>,
    data: &'a Path,
    directory: &'a Path,
) -> Result<(RestorePlace, Stored<'a>, Where<'a>), Error> {
    Ok(match (postgres, at) {
        (Some(postgres), Some(at)) => (
            RestorePlace::Postgres {
                host: Text::new(&at.host)?,
                port: u64::from(at.port).into(),
                database: Text::new(&at.database)?,
                schema: Text::new(&postgres.schema)?,
                data: Text::new(&whole(directory))?,
            },
            Stored::Postgres(postgres),
            Where::Postgres(&postgres.schema),
        ),
        _ => (
            RestorePlace::Directory(Text::new(&whole(directory))?),
            Stored::Directory(directory),
            Where::Directory(data),
        ),
    })
}

/// Makes the data directory and the file a start of `settings` locks in it, where either is
/// missing, as that start does, and returns the file's path: the token's where the identity is
/// development's, and the empty lock's where a call is known by an issuer's token.
///
/// # Errors
///
/// [`Error::Kept`] as [`Token::kept`] gives it, and [`Error::Locked`] as [`locked`] does.
fn prepared(settings: &Settings, directory: &Path) -> Result<PathBuf, Error> {
    if settings.text("identity.kind") == Some("oidc") {
        locked(directory)?;
        Ok(directory.join(LOCK))
    } else {
        Token::kept(directory)?;
        Ok(directory.join(FILE))
    }
}

/// Returns `directory`, resolved in the world, made whole, its links followed, as the plan's digest
/// names it; as it is where it cannot be.
fn whole(directory: &Path) -> String {
    (directory
        .canonicalize()
        .unwrap_or_else(|_| directory.to_path_buf()))
    .to_string_lossy()
    .into_owned()
}

/// Returns the plan of putting `copy` back at `place` over the store `store`, as its digest is made.
///
/// # Errors
///
/// [`Error::Wire`] where a space's name is no text, which a store never holds.
fn planned_of(
    place: &RestorePlace,
    copy: &Copied<'_>,
    store: Option<&Standing>,
) -> Result<RestorePlan, Error> {
    let plan = RestorePlan::new(place.clone(), copy.sha256);
    Ok(match store {
        Some(standing) => plan.standing(standing.era.into(), restore_heads(&standing.heads)?),
        None => plan,
    })
}

/// Returns `heads` as the plan's form holds them.
fn restore_heads(heads: &[Head]) -> Result<Vec<RestoreHead>, Error> {
    (heads.iter())
        .map(|head| {
            Ok(RestoreHead::new(
                Text::new(&head.space)?,
                head.generation.into(),
                head.revision.into(),
            ))
        })
        .collect()
}

/// The copy as the leaf read it: its path as the line gave it, its digest and its length.
struct Copied<'a> {
    /// The copy's path, as the line gave it.
    given: &'a str,
    /// The SHA-256 of its bytes.
    sha256: [u8; 32],
    /// How many bytes it holds.
    bytes: u64,
}
