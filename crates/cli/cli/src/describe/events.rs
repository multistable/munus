// SPDX-License-Identifier: Apache-2.0
//! The registry of the log: what each name of a server's log tells, the level of its line and
//! the meaning of each field its line may carry, written once in its table (`describe/events/registered.rs`).
//! `describe event <name>` gives a name's entry, and `docs/events.md` lists them all.

mod registered;

use std::fmt::Write as _;

use wire::{EventEntry, Name, Text};

pub(crate) use registered::REGISTERED;

use crate::Error;

/// Returns the entry of the name `name` of the log, as `describe event <name>` gives it, or
/// none where the log has no such name.
///
/// # Errors
///
/// [`Error`] when a text of the registry is one that the wire refuses, a fault of the program.
///
/// # Examples
///
/// ```
/// let entry = munus_cli::events::entry("log.dropped")?.ok_or("a name of the log")?;
/// assert_eq!(entry.fields()[0].0.as_str(), "lines");
/// assert!(munus_cli::events::entry("log.lost")?.is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn entry(name: &str) -> Result<Option<EventEntry>, Error> {
    let Some(registered) = REGISTERED.iter().find(|registered| registered.name == name) else {
        return Ok(None);
    };
    let mut fields = Vec::new();
    for (key, meaning) in registered.fields {
        fields.push((Name::new(key)?, Text::new(meaning)?));
    }
    Ok(Some(EventEntry::new(
        Text::new(registered.name)?,
        registered.level,
        Text::new(registered.meaning)?,
        fields,
    )))
}

/// Returns the names of the log that the meaning of `name` names, each written in backticks,
/// in the registry's order: those `describe event <name>` offers to describe next.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::events::named_by("task.ended"), ["act.landed"]);
/// assert!(munus_cli::events::named_by("log.dropped").is_empty());
/// ```
#[must_use]
pub fn named_by(name: &str) -> Vec<&'static str> {
    let Some(registered) = REGISTERED.iter().find(|registered| registered.name == name) else {
        return Vec::new();
    };
    (REGISTERED.iter().map(|other| other.name))
        .filter(|other| *other != name)
        .filter(|other| registered.meaning.contains(&format!("`{other}`")))
        .collect()
}

/// Returns the page of the log's names, `docs/events.md`, as Markdown: each name with its
/// level, what it tells and the fields its line carries, from the registry alone.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::events::page().contains("## `act.refused`"));
/// ```
#[must_use]
pub fn page() -> String {
    let mut page = String::from(INTRODUCTION);
    for registered in &REGISTERED {
        let _ = write!(
            page,
            "\n## `{}`\n\nLevel `{}`. {}\n",
            registered.name,
            registered.level.name(),
            registered.meaning
        );
        if !registered.fields.is_empty() {
            page.push_str("\n| Field | What it says |\n|---|---|\n");
            for (key, meaning) in registered.fields {
                let _ = writeln!(page, "| `{key}` | {meaning} |");
            }
        }
    }
    page
}

/// What the page says before its names.
const INTRODUCTION: &str = "# The log's events

A server, and a front, write their log as lines of JSON once they listen, an event a line: its name under `event`, its level under `level`, then its fields. [What the log says](install.md#read-what-happened) shows how to read it. The names, the fields and the levels are a stable surface, `log` in [the version policy](versioning.md): a reader ignores a field it does not know, and keeps a name it does not know as one unknown to it.

`munus describe event <name>` gives each name below as one entry. Each line says its level second, after its name: `error` where a person must act before what it tells works, `info` for everything the server goes on from by itself. A field whose text says when it is absent is then left out of the line, never written empty.

This page is written from the log's own registry by `cargo xtask gen`: edit the registry, never the page.
";

#[cfg(test)]
mod tests {
    use super::{entry, named_by};

    /// An event's next names are those its meaning names, and its entry is its registry's.
    ///
    /// Scenario: the entries of `task.ended`, whose meaning names `act.landed`; of `charter.unread`,
    /// whose meaning names `charter.extra`; of `wake.refused`, whose meaning names `bell.refused`; of
    /// `log.dropped`, which names none; and of `log.lost`, no name of the log.
    ///
    /// Expected behavior:
    /// - `task.ended` names `act.landed`, `charter.unread` names `charter.extra`, `wake.refused`
    ///   names `bell.refused`, and `log.dropped` names none;
    /// - `log.dropped`'s entry has the level `info` and the one field `lines`;
    /// - `log.lost` has no entry.
    #[test]
    fn an_event_names_what_its_meaning_names_and_its_entry_is_its_registry_s() {
        let dropped = entry("log.dropped").unwrap().unwrap();
        let keys: Vec<&str> = dropped
            .fields()
            .iter()
            .map(|(key, _)| key.as_str())
            .collect();

        assert_eq!(named_by("task.ended"), ["act.landed"]);
        assert_eq!(named_by("charter.unread"), ["charter.extra"]);
        assert_eq!(named_by("wake.refused"), ["bell.refused"]);
        assert_eq!(named_by("log.dropped"), Vec::<&str>::new());
        assert_eq!(dropped.level(), &wire::Open::Known(wire::Level::Info));
        assert_eq!(keys, ["lines"]);
        assert!(entry("log.lost").unwrap().is_none());
    }
}
