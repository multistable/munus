// SPDX-License-Identifier: Apache-2.0
//! Which form an output takes, and whether its rendering has colour, from the
//! line and the process's variables.
//!
//! The output is the one line of JSON unless a person asks for the readable
//! form: with `--human` on the line, with the variable `MUNUS_OUTPUT`, or with
//! `output` in the profile's file (`super`). The flag wins over the
//! variable, and the variable over the file. A value that is not understood,
//! the variable's or the profile's, is never read as the default: a line that the parser reads is
//! refused for it as `invalid_setting`, `--human` or not, and a line that the
//! parser refuses is refused for the line first. An empty value is no value. Colour is off when
//! `NO_COLOR` is set to any text that is not empty, and on a stream that is
//! not a terminal.

use std::ffi::OsString;

use super::{Profile, Unread};

/// The variable that asks for a form, as `--human` does.
pub const OUTPUT: &str = "MUNUS_OUTPUT";

/// The variable that turns colour off, whatever the stream.
pub const NO_COLOR: &str = "NO_COLOR";

/// The form of an output: what a reader is given.
///
/// # Examples
///
/// ```
/// use munus_cli::{Form, Settings};
///
/// let settings = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "human".into()));
/// assert_eq!(settings.form(), Ok(Some(Form::Human)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The output as one line of JSON: what every program reads.
    Json,
    /// The rendering for a person, made from the output alone.
    Human,
}

impl Form {
    /// Every form, by the value of `MUNUS_OUTPUT` that asks for it.
    const VALUES: [(&'static str, Self); 2] = [("json", Self::Json), ("human", Self::Human)];

    /// Every form's word, with what it says, in the order of [`Form::VALUES`].
    pub(crate) const TOLD: [(&'static str, &'static str); 2] = [
        (
            Self::Json.word(),
            "The output as one line of JSON: what every program reads.",
        ),
        (
            Self::Human.word(),
            "The rendering for a person, made from the output alone.",
        ),
    ];

    /// Returns the values of `MUNUS_OUTPUT` that are understood, as a refusal states them.
    /// Returns the form's name, as `MUNUS_OUTPUT` names it.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Human => "human",
        }
    }

    /// Returns the form `name` names, `json` or `human`; none for any other name.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::VALUES
            .iter()
            .find(|(value, _)| *value == name)
            .map(|(_, form)| *form)
    }

    pub(crate) fn expected() -> String {
        let values: Vec<String> = Self::VALUES
            .iter()
            .map(|(value, _)| format!("`{value}`"))
            .collect();
        values.join(" or ")
    }
}

/// Whether a rendering is painted for a terminal: colour only adds to what its words say.
///
/// # Examples
///
/// ```
/// let settings = munus_cli::Settings::read(|name| (name == "NO_COLOR").then(|| "1".into()));
/// assert_eq!(settings.colour(munus_cli::Stream::Terminal), munus_cli::Colour::Off);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// The rendering carries colour.
    On,
    /// The rendering is plain text.
    Off,
}

/// What a stream is attached to.
///
/// # Examples
///
/// ```
/// let settings = munus_cli::Settings::read(|_| None);
/// assert_eq!(settings.colour(munus_cli::Stream::Other), munus_cli::Colour::Off);
/// assert_eq!(settings.colour(munus_cli::Stream::Terminal), munus_cli::Colour::On);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// A terminal, where a person reads.
    Terminal,
    /// A file, a pipe, or anything else.
    Other,
}

/// What the process's variables and the profile say of the output: the form the profile asks for,
/// from `MUNUS_OUTPUT` or its file, and `NO_COLOR`, as it was set.
///
/// # Examples
///
/// ```
/// let settings = munus_cli::Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "loud".into()));
/// assert_eq!(settings.form().unwrap_err().value, "a text of 4 characters");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    profile: Result<Profile, Unread>,
    no_color: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: Ok(Profile::default()),
            no_color: None,
        }
    }
}

impl Settings {
    /// Returns the settings that `variable` gives, which returns a variable's value by its name,
    /// and the profile's file that it names, read at this call.
    ///
    /// A value that is not UTF-8 is read with each byte it cannot spell
    /// replaced, so it is refused as a value that is not understood.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_cli::Settings::read(|_| None), munus_cli::Settings::default());
    /// ```
    pub fn read(variable: impl Fn(&str) -> Option<OsString>) -> Self {
        Self {
            profile: Profile::read(&variable),
            no_color: variable(NO_COLOR).map(|value| value.to_string_lossy().into_owned()),
        }
    }

    /// Returns the form that `MUNUS_OUTPUT` asks for, else the profile's `output`: none when
    /// neither is set.
    ///
    /// # Errors
    ///
    /// [`Unread`], the setting, its value and what it takes, when the one read is neither `json`
    /// nor `human`, or the profile cannot be read.
    ///
    /// # Examples
    ///
    /// ```
    /// let settings = munus_cli::Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "json".into()));
    /// assert_eq!(settings.form(), Ok(Some(munus_cli::Form::Json)));
    /// ```
    pub fn form(&self) -> Result<Option<Form>, Unread> {
        match &self.profile {
            Ok(profile) => Ok(profile.output().map(|(form, _)| form)),
            Err(unread) => Err(unread.clone()),
        }
    }

    /// Returns whether a rendering written to `stream` carries colour.
    ///
    /// # Examples
    ///
    /// ```
    /// let settings = munus_cli::Settings::read(|name| (name == "NO_COLOR").then(|| "".into()));
    /// assert_eq!(settings.colour(munus_cli::Stream::Terminal), munus_cli::Colour::On);
    /// ```
    #[must_use]
    pub fn colour(&self, stream: Stream) -> Colour {
        let no_color = self
            .no_color
            .as_deref()
            .is_some_and(|value| !value.is_empty());
        match stream {
            Stream::Terminal if !no_color => Colour::On,
            Stream::Terminal | Stream::Other => Colour::Off,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Colour, Form, Settings, Stream};

    /// Returns the settings of a process whose only variables are `set`.
    fn settings(set: &[(&str, &str)]) -> Settings {
        let set: Vec<(String, String)> = set
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        Settings::read(|name| {
            set.iter()
                .find(|(given, _)| given == name)
                .map(|(_, value)| value.into())
        })
    }

    /// `MUNUS_OUTPUT` asks for either form, and any other value is not understood.
    ///
    /// Scenario: a process with no variable set, and processes whose one variable is
    /// `MUNUS_OUTPUT`, set in turn to the empty text, `json`, `human`, `Human` and `1`.
    ///
    /// Expected behavior:
    /// - unset and empty, the variable asks for no form;
    /// - `json` asks for JSON;
    /// - `human` asks for the readable form;
    /// - `Human` and `1` are not understood, and each is given back by its length alone, as a
    ///   credential may have been written there by mistake.
    #[test]
    fn the_variable_asks_for_either_form_and_refuses_any_other_value() {
        assert_eq!(settings(&[]).form(), Ok(None));
        assert_eq!(settings(&[("MUNUS_OUTPUT", "")]).form(), Ok(None));
        assert_eq!(
            settings(&[("MUNUS_OUTPUT", "json")]).form(),
            Ok(Some(Form::Json))
        );
        assert_eq!(
            settings(&[("MUNUS_OUTPUT", "human")]).form(),
            Ok(Some(Form::Human))
        );
        let refused = |value: &str| {
            settings(&[("MUNUS_OUTPUT", value)])
                .form()
                .map_err(|unread| (unread.setting, unread.value))
        };
        assert_eq!(
            refused("Human"),
            Err((
                "MUNUS_OUTPUT".to_owned(),
                "a text of 5 characters".to_owned()
            ))
        );
        assert_eq!(
            refused("1"),
            Err((
                "MUNUS_OUTPUT".to_owned(),
                "a text of 1 character".to_owned()
            ))
        );
    }

    /// A rendering has colour on a terminal, unless `NO_COLOR` is set to a text that is not
    /// empty.
    ///
    /// Scenario: a process with no variable set, writing to a terminal and to another
    /// stream; and a process whose one variable is `NO_COLOR`, set to `1` and to the empty
    /// text, writing to a terminal.
    ///
    /// Expected behavior:
    /// - with no variable, colour is on for a terminal;
    /// - with no variable, colour is off for another stream;
    /// - with `NO_COLOR` set to `1`, colour is off for a terminal;
    /// - with `NO_COLOR` empty, colour is on for a terminal.
    #[test]
    fn colour_needs_a_terminal_and_no_no_color() {
        assert_eq!(settings(&[]).colour(Stream::Terminal), Colour::On);
        assert_eq!(settings(&[]).colour(Stream::Other), Colour::Off);
        assert_eq!(
            settings(&[("NO_COLOR", "1")]).colour(Stream::Terminal),
            Colour::Off
        );
        assert_eq!(
            settings(&[("NO_COLOR", "")]).colour(Stream::Terminal),
            Colour::On
        );
    }

    /// The refusal of `MUNUS_OUTPUT` names every value that is understood.
    ///
    /// Scenario: the forms, each with the value of `MUNUS_OUTPUT` that asks for it.
    ///
    /// Expected behavior:
    /// - the values understood, as a refusal states them, are `` `json` or `human` ``,
    ///   asserted whole.
    #[test]
    fn the_refusal_names_every_value_understood() {
        assert_eq!(Form::expected(), "`json` or `human`");
    }
}
