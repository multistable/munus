// SPDX-License-Identifier: Apache-2.0
//! A setting of a server, as `describe setting <key>` gives it: one entry for each row of the
//! settings' reference page, a field for each of its columns.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Text;
use crate::expect;

/// A setting of a server, as `describe setting <key>` gives it: its key, what it takes, what it
/// says, its default and production's where it has them, its variable, and its option on the line
/// where it has one.
///
/// # Examples
///
/// ```
/// use munus_wire::{SettingEntry, Text};
///
/// let entry = SettingEntry::new(
///     Text::new("listen.port")?,
///     Text::new("an integer from 0 to 65535")?,
///     Text::new("The port it listens on.")?,
///     Text::new("MUNUS_LISTEN_PORT")?,
/// )
/// .defaulting(Some(Text::new("7117")?), None)
/// .on_the_line(Some(Text::new("--port")?));
/// assert_eq!(entry.default().map(Text::as_str), Some("7117"));
/// assert_eq!(entry.production(), None);
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SettingEntry {
    /// The setting's key, dotted, as the settings file and `munus config show` name it.
    name: Text,
    /// What the setting takes, as its reference page says it.
    takes: Text,
    /// What the setting says.
    meaning: Text,
    /// Its value where nothing sets it. Absent where it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    default: Option<Text>,
    /// Its value where nothing sets it in production, where production's differs from the default. Absent where production has none of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    production: Option<Text>,
    /// The variable of the process that sets it.
    variable: Text,
    /// The option of `munus serve` that sets it, and what that option gives where it gives the setting a value of its own. Absent where no option sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    option: Option<Text>,
}

/// How a setting's entry's fields are read.
#[derive(Deserialize)]
#[serde(remote = "SettingEntry")]
struct SettingEntryFields {
    /// The setting's key.
    name: Text,
    /// What it takes.
    takes: Text,
    /// What it says.
    meaning: Text,
    /// Its default, where it has one, never `null`.
    #[serde(default, deserialize_with = "expect::present")]
    default: Option<Text>,
    /// Production's default, where production has one, never `null`.
    #[serde(default, deserialize_with = "expect::present")]
    production: Option<Text>,
    /// Its variable.
    variable: Text,
    /// Its option on the line, where it has one, never `null`.
    #[serde(default, deserialize_with = "expect::present")]
    option: Option<Text>,
}

expect::own_object!(
    SettingEntry,
    fields SettingEntryFields,
    "a setting's entry, which is a JSON object"
);

impl SettingEntry {
    /// Returns the entry of the setting `name`, which takes what `takes` says, says what `meaning`
    /// says and is set by the variable `variable`, with no default, no production's and no option.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{SettingEntry, Text};
    ///
    /// let entry = SettingEntry::new(Text::new("store.url")?, Text::new("an address")?, Text::new("The database's address.")?, Text::new("MUNUS_STORE_URL")?);
    /// assert_eq!((entry.name(), entry.option()), ("store.url", None));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(name: Text, takes: Text, meaning: Text, variable: Text) -> Self {
        Self {
            name,
            takes,
            meaning,
            default: None,
            production: None,
            variable,
            option: None,
        }
    }

    /// Returns the entry with the default `default` and production's `production`, each where it
    /// has one.
    #[must_use]
    pub fn defaulting(self, default: Option<Text>, production: Option<Text>) -> Self {
        Self {
            default,
            production,
            ..self
        }
    }

    /// Returns the entry with the option on the line `option`, where it has one.
    #[must_use]
    pub fn on_the_line(self, option: Option<Text>) -> Self {
        Self { option, ..self }
    }

    /// Returns the setting's key.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns what the setting takes.
    #[must_use]
    pub fn takes(&self) -> &str {
        self.takes.as_str()
    }

    /// Returns what the setting says.
    #[must_use]
    pub fn meaning(&self) -> &str {
        self.meaning.as_str()
    }

    /// Returns its default, where it has one.
    #[must_use]
    pub const fn default(&self) -> Option<&Text> {
        self.default.as_ref()
    }

    /// Returns production's default, where production has one of its own.
    #[must_use]
    pub const fn production(&self) -> Option<&Text> {
        self.production.as_ref()
    }

    /// Returns the variable that sets it.
    #[must_use]
    pub fn variable(&self) -> &str {
        self.variable.as_str()
    }

    /// Returns its option on the line, where it has one.
    #[must_use]
    pub const fn option(&self) -> Option<&Text> {
        self.option.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::SettingEntry;
    use crate::Text;

    /// Returns the text `text`.
    fn text(text: &str) -> Text {
        Text::new(text).unwrap()
    }

    /// A setting's entry is written in its fields' order, what it lacks left out, and read back as
    /// it was.
    ///
    /// Scenario: the entry of `listen.port`, with a default and an option and no production's;
    /// and the entry of `store.url`, with none of the three.
    ///
    /// Expected behavior:
    /// - the first is written whole, with no `production`;
    /// - the second is written whole, with no `default`, `production` or `option`;
    /// - each reads back as it was.
    #[test]
    fn a_setting_s_entry_leaves_out_what_it_lacks_and_reads_back() {
        let port = SettingEntry::new(
            text("listen.port"),
            text("an integer"),
            text("The port."),
            text("MUNUS_LISTEN_PORT"),
        )
        .defaulting(Some(text("7117")), None)
        .on_the_line(Some(text("--port")));
        let url = SettingEntry::new(
            text("store.url"),
            text("an address"),
            text("The address."),
            text("MUNUS_STORE_URL"),
        );

        let written = [
            serde_json::to_string(&port).unwrap(),
            serde_json::to_string(&url).unwrap(),
        ];

        assert_eq!(
            written,
            [
                r#"{"name":"listen.port","takes":"an integer","meaning":"The port.","default":"7117","variable":"MUNUS_LISTEN_PORT","option":"--port"}"#,
                r#"{"name":"store.url","takes":"an address","meaning":"The address.","variable":"MUNUS_STORE_URL"}"#,
            ]
        );
        assert_eq!(
            serde_json::from_str::<SettingEntry>(&written[0]).unwrap(),
            port
        );
        assert_eq!(
            serde_json::from_str::<SettingEntry>(&written[1]).unwrap(),
            url
        );
    }

    /// A field a setting's entry lacks is left out, never `null`, and one a later version adds is
    /// passed over.
    ///
    /// Scenario: an entry whose `default` is `null`, and one with a field `scope` this version
    /// does not know.
    ///
    /// Expected behavior:
    /// - the first is refused;
    /// - the second reads as the entry it holds with no `scope`.
    #[test]
    fn a_null_field_is_refused_and_a_later_one_is_passed_over() {
        let null = r#"{"name":"a.b","takes":"t","meaning":"m","default":null,"variable":"V"}"#;
        let later = r#"{"name":"a.b","takes":"t","meaning":"m","variable":"V","scope":"s"}"#;

        assert!(serde_json::from_str::<SettingEntry>(null).is_err());
        assert_eq!(
            serde_json::from_str::<SettingEntry>(later).unwrap(),
            SettingEntry::new(text("a.b"), text("t"), text("m"), text("V"))
        );
    }
}
