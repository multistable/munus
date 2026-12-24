// SPDX-License-Identifier: Apache-2.0
//! The leaf `migrate`: a store on Postgres made, or moved forward to the version this program
//! reads, under a lock of the session's, through the database's own address for migrations; or,
//! with `--plan`, what that would do, changing nothing. It reads the settings as `munus serve`
//! does, from the same options, file and variables (`super::settled`), so it migrates the store
//! that a server on the same settings opens; of the files they name, it holds readable the
//! password's alone, since it rings no door and needs no workload token.
//!
//! The store makes its own tables, and nothing else: never a database, a schema, a role or an
//! extension; and it never moves a store back. A store in memory or in a directory is made, and
//! moved forward, at its start: `migrate` has nothing to do there, and says so.
//!
//! The migration is the program's composition's (`super::Server::migrate`), which the world holds
//! where the program gave it one; a world with none, a test's or the tree's own, migrates no store
//! on Postgres, and refuses as a fault of the program.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Outcome, Path, Reason, Text};

use super::settings::schema;
use super::settings::{Reading, STORES, Settings};
use super::{Asked, Migrated, Moved, OPTIONS, Postgres, parameters, settled};
use crate::command::{Ran, options_alone};
use crate::describe::told;
use crate::{Command, Error, Tree, answer};

/// The leaf's path.
const PATH: &str = "migrate";

/// The longest it takes, in seconds: a lock waited for, and the tables made or moved.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(120) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// The reasons a migration of a store on Postgres is refused with, for what the store found, and
/// for another migration that held the lock past the time this one waits for it, which the same
/// migration made again may pass, and a store a later release wrote: the leaf lists them all, and states no line for them, since no
/// line the command tree runs reaches a database.
const UNPROVOKED: [Reason; 4] = [
    Reason::StoreUntrusted,
    Reason::DatabaseRefused,
    Reason::SchemaLocked,
    Reason::StoreAhead,
];

/// Returns the leaf `migrate`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Makes or moves forward a store on Postgres, under a lock, through `store.migrate_url`; `--plan` says what it would do.",
        )?,
        Text::new(&format!("munus {PATH} {OPTIONS} [--plan]"))?,
        Effect::Act,
        TIMEOUT,
    );
    let mut options = parameters();
    if let Some(properties) = options.get_mut("properties").and_then(Value::as_object_mut) {
        properties.insert(
            "plan".to_owned(),
            json!({
                "description": "Says what the migration would do, and changes nothing.",
                "type": "boolean"
            }),
        );
    }
    leaf.parameters = serde_json::from_value(options)?;
    leaf.result = serde_json::from_value(result())?;
    for example in ["munus migrate", "munus migrate --plan"] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::SettingsRefused, "munus migrate --mode production"),
        (Reason::UnknownOption, "munus migrate --host 0.0.0.0"),
        (Reason::InvalidValue, "munus migrate --port 65536"),
        (
            Reason::InvalidUsage,
            "munus migrate --space dev --space eng",
        ),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of the leaf's result: where the store is kept, whether it was a plan, and,
/// for a store on Postgres, its schema, the version it held, the one it reaches and how.
fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "migrate": {
                "type": "object",
                "description": "Where the store is kept, whether it was a plan, and, for a store on Postgres, its schema, the version it held, the one it reaches and how.",
                "properties": {
                    "storage": schema::restating(told::listed(STORES), "store.kind"),
                    "plan": told::described(json!({ "type": "boolean" }), "Whether it was a plan, `--plan`: what a migration would do, changing nothing."),
                    "schema": schema::restating(json!({ "type": "string", "minLength": 1 }), "store.schema"),
                    "held": told::described(json!({ "type": ["integer", "null"] }), "The version the schema held, none where it held no store."),
                    "reaches": told::described(json!({ "type": "integer" }), "The version it reaches, the one the program reads."),
                    "moved": told::described(told::listed(&Moved::TOLD), "How it reaches it.")
                },
                "required": ["storage", "plan"],
                "additionalProperties": false
            }
        },
        "required": ["migrate"],
        "additionalProperties": false
    })
}

/// Reads and checks the settings as `serve` does, but for the workload token's file, which it never
/// reads, and migrates the store on Postgres they name, or says what that would do; a store kept
/// otherwise is said to need nothing.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    match settled(tree.world(), &args, Reading::Migrating) {
        Ok(settings) => migrated(tree, args, &settings),
        Err(refusal) => answer::helped(PATH, Some(args), *refusal),
    }
}

/// Migrates the store on Postgres that `settings`, which their check passed, name, or says what
/// that would do, as `args` ask; a store kept otherwise is said to need nothing.
fn migrated(tree: &Tree, args: Map<String, Value>, settings: &Settings) -> Ran {
    let plan = args.get("plan").and_then(Value::as_bool) == Some(true);
    let asked = if plan { Asked::Plan } else { Asked::Apply };
    let storage = settings.text("store.kind").unwrap_or_default().to_owned();
    if storage != "postgres" {
        let result = json!({ "migrate": { "storage": storage, "plan": plan } });
        return Ok((Outcome::Result { args, result }, Vec::new()));
    }
    let postgres = Postgres::of(settings)?;
    let server = tree.world().server().ok_or(Error::Unmigrated)?;
    match server.migrate(&postgres, asked) {
        Ok(migrated) => {
            let result = json!({ "migrate": described(&postgres, asked, migrated) });
            Ok((Outcome::Result { args, result }, Vec::new()))
        }
        Err(refused @ Error::Database(_)) => match refused.refusal() {
            Some(refusal) => answer::helped(PATH, Some(args), refusal),
            None => Err(Error::Unmigrated),
        },
        Err(fault) => Err(fault),
    }
}

/// Returns what the leaf says of the migration `migrated` of `postgres`, as `asked`.
fn described(postgres: &Postgres, asked: Asked, migrated: Migrated) -> Value {
    json!({
        "storage": "postgres",
        "plan": asked == Asked::Plan,
        "schema": postgres.schema,
        "held": migrated.held,
        "reaches": migrated.reaches,
        "moved": migrated.moved.word()
    })
}
