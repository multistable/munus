// SPDX-License-Identifier: Apache-2.0
//! An event of a server's log, as `describe event <name>` gives it: its name, its level, what it
//! tells, and each field its line carries, with its meaning.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::entry::Keys;
use super::level::Level;
use crate::expect;
use crate::{Name, Open, Text};

/// An event of a server's log, as `describe event <name>` gives it: its name, the level of its
/// line, what it tells, and the key of each field its line carries after `event` and `level`, with
/// its meaning, in the line's order.
///
/// # Examples
///
/// ```
/// use munus_wire::{EventEntry, Level, Name, Open, Text};
///
/// let entry = EventEntry::new(
///     Text::new("log.dropped")?,
///     Level::Info,
///     Text::new("The log had no room for this many lines.")?,
///     vec![(Name::new("lines")?, Text::new("How many lines were dropped.")?)],
/// );
/// assert_eq!(entry.level(), &Open::Known(Level::Info));
/// assert_eq!(entry.fields()[0].0.as_str(), "lines");
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct EventEntry {
    /// The event's name, as its line gives it under `event`: fixed, lower case and dotted.
    name: Text,
    /// The level of its line, as it gives it under `level`: `error` where a person must act before what it tells works, `info` for everything the server goes on from by itself.
    level: Open<Level>,
    /// What the event tells.
    meaning: Text,
    /// The key of each field its line carries after `event` and `level`, with its meaning, in the line's order.
    fields: Keys,
}

/// How an event's entry's fields are read.
#[derive(Deserialize)]
#[serde(remote = "EventEntry")]
struct EventEntryFields {
    /// The event's name.
    name: Text,
    /// The level of its line, known to this version or not.
    level: Open<Level>,
    /// What the event tells.
    meaning: Text,
    /// Each field's key and meaning, a key given once.
    fields: Keys,
}

expect::own_object!(
    EventEntry,
    fields EventEntryFields,
    "an event's entry, which is a JSON object"
);

impl EventEntry {
    /// Returns the entry of the event `name`, whose line has the level `level`, which tells what
    /// `meaning` says, and whose line carries `fields`, each key with its meaning, in order; a key
    /// given again gives its meaning in its first place.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{EventEntry, Level, Text};
    ///
    /// let entry = EventEntry::new(Text::new("server.stopped")?, Level::Info, Text::new("The server stopped.")?, Vec::new());
    /// assert_eq!(entry.name(), "server.stopped");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn new(name: Text, level: Level, meaning: Text, fields: Vec<(Name, Text)>) -> Self {
        let mut keys: Vec<(Name, Text)> = Vec::new();
        for (key, text) in fields {
            match keys.iter_mut().find(|(given, _)| *given == key) {
                Some((_, held)) => *held = text,
                None => keys.push((key, text)),
            }
        }
        Self {
            name,
            level: Open::Known(level),
            meaning,
            fields: Keys(keys),
        }
    }

    /// Returns the event's name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns the level of the event's line, known to this version or not.
    #[must_use]
    pub const fn level(&self) -> &Open<Level> {
        &self.level
    }

    /// Returns what the event tells.
    #[must_use]
    pub fn meaning(&self) -> &str {
        self.meaning.as_str()
    }

    /// Returns each field the event's line carries after `event` and `level`, with its meaning,
    /// in the line's order.
    #[must_use]
    pub fn fields(&self) -> &[(Name, Text)] {
        &self.fields.0
    }
}

#[cfg(test)]
mod tests {
    use crate::{Level, Name, Open, Text};

    use super::EventEntry;

    /// Returns the text `text`.
    fn text(text: &str) -> Text {
        Text::new(text).unwrap()
    }

    /// An event's entry is written with its fields in their order, and read back as it was.
    ///
    /// Scenario: the entry of `log.dropped`, at the level `info`, with the field `lines` given
    /// twice, the second time with another meaning.
    ///
    /// Expected behavior:
    /// - the entry is written whole as
    ///   `{"name":"log.dropped","level":"info","meaning":"Lines dropped.","fields":{"lines":"How many."}}`,
    ///   the field once, with the meaning given last;
    /// - the line reads back as the entry.
    #[test]
    fn an_event_s_entry_is_written_in_order_and_reads_back() {
        let entry = EventEntry::new(
            text("log.dropped"),
            Level::Info,
            text("Lines dropped."),
            vec![
                (Name::new("lines").unwrap(), text("A count.")),
                (Name::new("lines").unwrap(), text("How many.")),
            ],
        );

        let line = serde_json::to_string(&entry).unwrap();

        assert_eq!(
            line,
            r#"{"name":"log.dropped","level":"info","meaning":"Lines dropped.","fields":{"lines":"How many."}}"#
        );
        assert_eq!(serde_json::from_str::<EventEntry>(&line).unwrap(), entry);
    }

    /// A later version's level is kept, and a field given twice in a line is refused.
    ///
    /// Scenario: an entry whose level is `warn`, which this version does not know; and an entry
    /// whose fields give `lines` twice.
    ///
    /// Expected behavior:
    /// - the first reads, its level unknown and keeping the text `warn`;
    /// - the second is refused, the error naming the key `lines` given twice.
    #[test]
    fn a_later_level_is_kept_and_a_field_given_twice_is_refused() {
        let later = r#"{"name":"a.b","level":"warn","meaning":"M.","fields":{}}"#;
        let twice =
            r#"{"name":"a.b","level":"info","meaning":"M.","fields":{"lines":"A.","lines":"B."}}"#;

        let read = serde_json::from_str::<EventEntry>(later).unwrap();
        let refused = serde_json::from_str::<EventEntry>(twice).unwrap_err();

        let Open::Unknown(level) = read.level() else {
            panic!("`warn` is no level of this version");
        };
        assert_eq!(level.as_str(), "warn");
        assert!(
            refused.to_string().contains("`lines` is given twice"),
            "{refused}"
        );
    }
}
