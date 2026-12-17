// SPDX-License-Identifier: Apache-2.0
//! A message, and the entry of the act that made it, as a scan reads them (`ScannedMessage`,
//! `ScannedEntry`): what finds the entry of a message's act, and the name its author gave its
//! conversation, read straight from the bytes the store holds, without reading the rest into its
//! type; as a scan of a seat's tasks reads the conversation of each task it keeps.
//!
//! Each reader names every field of the current spelling's value, and its envelope's, reading those
//! it keeps and skipping the others unread. Where it is not sure, as `scanned` says of a task, the
//! whole reader decides; what it skips it does not check. Held to the
//! whole readers over every spelling's file of values (`tests/machine/spell/scanned.rs`).

use kernel::shape::envelope::Said;
use kernel::shape::ledger::{Entry, Fact, Id, Name, Time};
use kernel::shape::machine::Grade;
use kernel::shape::parties::Author;
use kernel::shape::saying::Message;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

use super::scanned::{Lifetime, spelled};
use super::spelling::{Spelling, Unread};
use super::{SPELLING, read_entry, read_fact};

/// The name of the field in which a send's entry keeps the name its author gave the conversation.
const CONTEXT: &str = "context";

/// A message as a scan reads it: what finds the entry of its act, its thread, and the grade its
/// audience reads it at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScannedMessage {
    /// Its id.
    pub id: Id,
    /// The act that made it.
    pub act: Id,
    /// Who made that act.
    pub author: Author,
    /// Its thread.
    pub thread: Name,
    /// The grade its audience reads it at.
    pub grade: Grade,
    /// When it was said: its envelope's start.
    pub at: Time,
}

/// An entry as a scan reads it: what it is recorded under, and the name of a conversation its act
/// declared, where it declared one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScannedEntry {
    /// The id it is recorded under.
    pub id: Id,
    /// Its author.
    pub author: Author,
    /// The name its act gave the conversation, where it gave one.
    pub context: Option<Name>,
}

/// Reads a message as a scan does from the bytes the whole reader reads; none where they hold no
/// message.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no fact of a spelled kind; and where a message of the current
/// spelling holds a field this reader does not name.
pub fn scanned_message(bytes: &[u8]) -> Result<Option<ScannedMessage>, Unread> {
    match super::kind(bytes) {
        Some("message") => {}
        Some(_) => {
            super::door::read_row(bytes)?;
            return Ok(None);
        }
        None => return whole_message(bytes),
    }
    match message_only(bytes) {
        Some(message) => Ok(Some(message)),
        None => whole_message(bytes),
    }
}

/// Reads a message as a scan does, the lean way alone: none wherever it is not sure, as
/// `spell::scan_only` reads a task.
#[must_use]
pub fn message_only(bytes: &[u8]) -> Option<ScannedMessage> {
    if spelled(bytes) != Some(SPELLING) {
        return None;
    }
    let message = serde_json::from_slice::<KeptMessage>(bytes).ok()?.message;
    Some(ScannedMessage {
        id: Id(message.id),
        act: Id(message.envelope.source.act),
        author: Author::get(&message.envelope.source.author).ok()?,
        thread: Name(message.thread),
        grade: Grade::get(&message.envelope.audience.grade).ok()?,
        at: Time(message.envelope.lifetime.started),
    })
}

/// Reads a message from `bytes` with the whole reader; none where they hold a fact of another kind.
fn whole_message(bytes: &[u8]) -> Result<Option<ScannedMessage>, Unread> {
    let fact = read_fact(bytes)?;
    Ok(if let Fact::Message(message) = &fact {
        Some(of_message(message))
    } else {
        None
    })
}

/// Reads an entry as a scan does from the bytes the whole reader ([`read_entry`]) reads: the lean
/// way where it is sure, else whole.
///
/// # Errors
///
/// An [`Unread`] where the whole reader refuses the bytes.
pub fn scanned_entry(bytes: &[u8]) -> Result<ScannedEntry, Unread> {
    match entry_only(bytes) {
        Some(entry) => Ok(entry),
        None => read_entry(bytes).map(|entry| of_entry(&entry)),
    }
}

/// Reads an entry as a scan does, the lean way alone: none wherever it is not sure.
#[must_use]
pub fn entry_only(bytes: &[u8]) -> Option<ScannedEntry> {
    if spelled(bytes) != Some(SPELLING) {
        return None;
    }
    let entry = serde_json::from_slice::<KeptEntry>(bytes).ok()?.entry;
    let mut context = None;
    for (field, said) in &entry.declared.fields {
        if field == CONTEXT
            && context.is_none()
            && let Some(name) = said.get("Name")
        {
            context = Some(Name(name.as_str()?.to_owned()));
        }
    }
    Some(ScannedEntry {
        id: Id(entry.id),
        author: Author::get(&entry.author).ok()?,
        context,
    })
}

/// Returns a message as a scan reads it, from the whole message.
#[must_use]
pub fn of_message(message: &Message) -> ScannedMessage {
    ScannedMessage {
        id: message.id.clone(),
        act: message.envelope.source.act.clone(),
        author: message.envelope.source.author.clone(),
        thread: message.thread.clone(),
        grade: message.envelope.audience.grade,
        at: message.envelope.lifetime.started,
    }
}

/// Returns an entry as a scan reads it, from the whole entry.
#[must_use]
pub fn of_entry(entry: &Entry) -> ScannedEntry {
    let context = (entry.declared.fields.iter()).find_map(|(field, said)| match said {
        Said::Name(name) if field.0 == CONTEXT => Some(name.clone()),
        Said::Name(_)
        | Said::Seat(_)
        | Said::Seats(_)
        | Said::Digest(_)
        | Said::Number(_)
        | Said::Waits(_)
        | Said::Lines(_) => None,
    });
    ScannedEntry {
        id: entry.id.clone(),
        author: entry.author.clone(),
        context,
    }
}

/// The bytes of a message of the current spelling.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct KeptMessage {
    /// Skipped.
    spelling: IgnoredAny,
    /// The message.
    message: MessageFields,
}

/// A message's fields, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct MessageFields {
    /// Its id.
    id: String,
    /// Its envelope.
    envelope: Envelope,
    /// Skipped.
    to: IgnoredAny,
    /// Its thread.
    thread: String,
    /// Skipped.
    synopsis: IgnoredAny,
    /// Skipped.
    content: IgnoredAny,
}

/// An envelope's fields, each named, its source and its audience read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Envelope {
    /// Skipped.
    kind: IgnoredAny,
    /// Its source.
    source: Source,
    /// Skipped.
    parties: IgnoredAny,
    /// Skipped.
    scope: IgnoredAny,
    /// Skipped.
    about: IgnoredAny,
    /// Its audience.
    audience: Audience,
    /// Its lifetime.
    lifetime: Lifetime,
    /// Skipped.
    declared: IgnoredAny,
    /// Skipped.
    observed: IgnoredAny,
    /// Skipped.
    evidence: IgnoredAny,
    /// Skipped.
    serves: IgnoredAny,
}

/// A source's fields, each named, its act and author read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Source {
    /// Its act.
    act: String,
    /// Its author.
    author: Value,
    /// Skipped.
    behalf: IgnoredAny,
    /// Skipped.
    parent: IgnoredAny,
    /// Skipped.
    epochs: IgnoredAny,
}

/// An audience's fields, each named, its grade read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Audience {
    /// Skipped.
    parties: IgnoredAny,
    /// Its grade.
    grade: Value,
    /// Skipped.
    timing: IgnoredAny,
}

/// The bytes of an entry of the current spelling.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct KeptEntry {
    /// Skipped.
    spelling: IgnoredAny,
    /// The entry.
    entry: EntryFields,
}

/// An entry's fields, each named.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct EntryFields {
    /// Skipped.
    generation: IgnoredAny,
    /// Skipped.
    revision: IgnoredAny,
    /// Skipped.
    time: IgnoredAny,
    /// Its author.
    author: Value,
    /// Skipped.
    act: IgnoredAny,
    /// What its act declared.
    declared: Declared,
    /// The id it is recorded under.
    id: String,
    /// Skipped.
    digest: IgnoredAny,
    /// Skipped.
    outcome: IgnoredAny,
    /// Skipped.
    effects: IgnoredAny,
}

/// What an act declared, each field named, its named fields read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "each field the spelling holds is named, read or skipped"
)]
struct Declared {
    /// Skipped.
    said: IgnoredAny,
    /// Its named fields.
    fields: Vec<(String, Value)>,
    /// Skipped.
    budgets: IgnoredAny,
}
