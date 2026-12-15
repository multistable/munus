// SPDX-License-Identifier: Apache-2.0
//! The leaf `card`: what a session says of itself at its seat, for whoever asks what its address is
//! for. It is read from a file that holds the whole card, as the wire's `card` spells it but for its
//! `registration`, which is the session's own, and stands in place of the card before it, whole: so
//! the file is all that is said, and the same line run again says the same.
//!
//! A field that no card has is refused and named, where the wire's reader would leave it out: a
//! card that misspells what it says would otherwise be kept without it, and nothing would tell. A
//! key given twice in one object is refused and named, as the wire's reader refuses it.

use std::path::Path as FilePath;

use serde_json::{Map, Value, json};
use wire::{Card, CardSeen, Effect, Leaf, Reason, Refusal, Signal, Text};

use super::super::act::{Through, through};
use super::{READS, answered, arg, declared, valued};
use crate::bound::{DIRECTORY, cut};
use crate::session::{Stopped, ran};
use crate::{Command, Error, Ran, Tree, World};

/// The leaf's path.
const PATH: &str = "card";

/// The argument that names the file.
const FILE: &str = "file";

/// The field of a card that names whose it is, which the leaf fills in.
const REGISTRATION: &str = "registration";

/// Returns the leaf `card`.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(super) fn command() -> Result<Command, Error> {
    let properties = json!({ FILE: {
        "description": "A file that holds the whole card as JSON: `name`, `summary`, `version`, `skills` (each an `id` and a `summary`, and where they help a `name`, `tags` and `examples`), `accepts`, `gives`, and how its runtime is reached, `wait`, `repeat_safe`, `shared_state`, `wakeable` and `arrivals_wake`, each where it is said.",
        "type": "string",
        "minLength": 1,
        "maxLength": DIRECTORY
    }});
    declared(
        (PATH, Effect::Signal),
        "Says what the session's address is for: its whole card, from a JSON file.",
        "munus card <file>",
        (properties, &[FILE]),
        (serde_json::from_str(wire::SIGNALLED_SCHEMA)?, READS),
        &["munus card card.json"],
        &[
            (Reason::Unavailable, "munus card card-lost.json"),
            (Reason::NotRunning, "munus card card-gone.json"),
            (Reason::InvalidValue, "munus card nowhere.json"),
            (Reason::InvalidUsage, "munus card"),
            (Reason::UnknownOption, "munus card card.json --name Bo"),
        ],
        &[Reason::NotARegistration],
        (file_word, run),
    )
}

/// Reads exactly one word after the path, as the file.
fn file_word(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [file] => Ok(Map::from_iter([(FILE.to_owned(), Value::from(*file))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Runs `card`.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = said(tree.world(), &args);
    ran(PATH, args, came, Vec::new())
}

/// Says the card that the file of `args` holds, as the registration of the session at the world's
/// key, and returns what munus kept of it.
fn said(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let Through { key, session, .. } = through(world)?;
    let hold = (session.hold.as_deref())
        .ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_session(&key.text))))?;
    let card = card(world, &arg(args, FILE), hold)?;
    let signal = Signal::Card(card);
    answered(world, args, |world, _, _, call| {
        valued(world.plane().signal(call, &signal))
    })
}

/// Returns the card that the file at `named` holds, of the registration `hold`.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_value`, naming the file and what was expected of it: one this
/// user can read, of no more than a call's body; a card as JSON, which names no `registration`, no
/// field that a card, or a skill of it, does not have, and no key twice in one object.
fn card(world: &World, named: &str, hold: &str) -> Result<Card, Stopped> {
    let refused = |expected: String| -> Stopped {
        let made = || -> Result<Refusal, wire::Error> {
            Ok(Refusal::invalid_value(
                &Text::new(&format!("<{FILE}>"))?,
                &Text::new(&cut(named))?,
                &Text::new(&expected)?,
            ))
        };
        made().map_or_else(Stopped::from, |refusal| Stopped::Refused(Box::new(refusal)))
    };
    let path = world.resolved(FilePath::new(named));
    let short = std::fs::metadata(&path)
        .is_ok_and(|about| usize::try_from(about.len()).is_ok_and(|long| long <= wire::BODY_BOUND));
    let text = (short.then(|| std::fs::read_to_string(&path).ok()))
        .flatten()
        .ok_or_else(|| {
            refused(format!(
                "a file that this user can read, of at most {} bytes, that holds a card as JSON",
                wire::BODY_BOUND
            ))
        })?;
    let given: Map<String, Value> = serde_json::from_str(&text)
        .map_err(|said| refused(format!("a file that holds a card as a JSON object: {said}")))?;
    if given.contains_key(REGISTRATION) {
        return Err(refused(format!(
            "a card that names no `{REGISTRATION}`, which is the session's own and filled in"
        )));
    }
    if let Some((of, unknown, known)) = strange(&given)? {
        return Err(refused(format!(
            "{of} whose every field is one of {known}, and `{unknown}` is none"
        )));
    }
    // The text, not `given`, whose reading kept the last of a key given twice: the wire's reader
    // refuses one, as the server does, where the last would take back what the first said.
    let seen: CardSeen = serde_json::from_str(&text)
        .map_err(|said| refused(format!("a card as the wire spells it: {said}")))?;
    let mut card = Card::new(Text::new(hold)?, seen.wait);
    card.repeat_safe = seen.repeat_safe;
    card.shared_state = seen.shared_state;
    card.waking = seen.waking;
    card.purpose = seen.purpose;
    Ok(card)
}

/// Returns the first field of `given`, a card, or of a skill of it, that neither has: what it is a
/// field of, its name, and every field that one has; none where each is known. The fields are the
/// wire's own schema's.
fn strange(given: &Map<String, Value>) -> Result<Option<(&'static str, String, String)>, Error> {
    let schema: Value = serde_json::from_str(wire::SIGNAL_SCHEMA)?;
    let skills = (given
        .get("skills")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .filter_map(Value::as_object)
    .map(|skill| ("a skill", "Skill", skill));
    for (of, shape, fields) in std::iter::once(("a card", "Card", given)).chain(skills) {
        let known = (schema.pointer(&format!("/$defs/{shape}/properties")))
            .and_then(Value::as_object)
            .ok_or(Error::Json)?;
        if let Some(unknown) = fields.keys().find(|field| !known.contains_key(*field)) {
            let known: Vec<String> = (known.keys())
                .filter(|field| *field != REGISTRATION)
                .map(|field| format!("`{field}`"))
                .collect();
            return Ok(Some((of, cut(unknown), known.join(", "))));
        }
    }
    Ok(None)
}
