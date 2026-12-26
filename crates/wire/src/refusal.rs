// SPDX-License-Identifier: Apache-2.0
//! A refusal: what an output carries when the command did not do what was asked.

mod acts;
mod guards;
mod http;
mod plane;
mod reach;
mod restore;
mod session;
mod start;

use serde_json::{Map, Value};

use crate::{Answers, Code, Natural, Open, Reason, Text};

/// What an output carries when the command did not do what was asked: its `error`, with the code, the reason, who can clear it, the message and the details, and its `fix`.
///
/// A refusal is made by the constructor of its reason, such as
/// [`Refusal::unknown_option`], which takes the values its details carry, so
/// that its message and its fix are always the plane's own text and its
/// details hold the keys that the reason declares, and only the key beyond them
/// that its constructor names, as [`Refusal::id_conflict`] names `recorded`.
/// One read from the wire holds what the line carried: its code and who can
/// clear it are always its reason's, but its message and its fix may be a later
/// version's wording. Its fields are read through methods.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, Open, Reason, Refusal};
///
/// let refusal = Refusal::unknown_option(&munus_wire::Text::new("--tto")?);
/// assert_eq!(refusal.code(), Code::Usage);
/// assert_eq!(refusal.reason(), &Open::Known(Reason::UnknownOption));
/// assert_eq!(refusal.fix(), Reason::UnknownOption.fix());
/// assert_eq!(refusal.details()["option"], "--tto");
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    code: Code,
    reason: Open<Reason>,
    answers: Option<Open<Answers>>,
    message: Text,
    details: Map<String, Value>,
    fix: Text,
}

impl Refusal {
    /// Returns the refusal for `reason`, with the reason's code, message and
    /// fix, and details that pair each key the reason declares with the value
    /// of `values` at its place.
    pub(crate) fn new(reason: Reason, values: &[&Text]) -> Self {
        Self {
            code: reason.code(),
            reason: Open::Known(reason),
            answers: Some(Open::Known(reason.answers())),
            message: Text::registered(reason.message()),
            details: reason
                .details()
                .iter()
                .zip(values)
                .map(|((key, _), value)| ((*key).to_owned(), Value::from(value.as_str())))
                .collect(),
            fix: Text::registered(reason.fix()),
        }
    }

    /// Returns this refusal carrying the text `value` under `key`, a key beside those its reason
    /// declares.
    pub(crate) fn carrying(mut self, key: &str, value: &str) -> Self {
        (self.details).insert(key.to_owned(), Value::from(value));
        self
    }

    /// Returns the refusal with `items` named under `key` as a list of texts beyond the keys its
    /// reason declares, as the plane names the nearest names of a lookup that missed, or who holds a
    /// full seat's places.
    pub(crate) fn listing(mut self, key: &str, items: &[Text]) -> Self {
        self.details.insert(
            key.to_owned(),
            Value::from(items.iter().map(Text::as_str).collect::<Vec<_>>()),
        );
        self
    }

    /// Returns the message and the fix, as the texts they are.
    pub(crate) const fn texts(&self) -> (&Text, &Text) {
        (&self.message, &self.fix)
    }

    /// Returns the refusal as it came on the wire, part by part, with who can clear it as the
    /// reader found it.
    pub(crate) const fn read(
        code: Code,
        reason: Open<Reason>,
        answers: Option<Open<Answers>>,
        message: Text,
        details: Map<String, Value>,
        fix: Text,
    ) -> Self {
        Self {
            code,
            reason,
            answers,
            message,
            details,
            fix,
        }
    }

    /// Returns the code, which a program branches on.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Refusal::unknown_name(&munus_wire::Text::new("x")?).code(), munus_wire::Code::NotFound);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// Returns the reason, which a program branches on, known to this version or not.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Open, Reason, Refusal};
    ///
    /// let refusal = Refusal::invalid_usage(&munus_wire::Text::new("munus describe <name>")?);
    /// assert_eq!(refusal.reason(), &Open::Known(Reason::InvalidUsage));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn reason(&self) -> &Open<Reason> {
        &self.reason
    }

    /// Returns who can clear the refusal: the member its line carried, a later one kept as its
    /// text; where the line carried none, its reason's own, or none for a reason this version does
    /// not know. A program may branch on it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Answers, Open, Refusal};
    ///
    /// assert_eq!(Refusal::hops().answers(), Some(&Open::Known(Answers::Owner)));
    /// ```
    #[must_use]
    pub const fn answers(&self) -> Option<&Open<Answers>> {
        self.answers.as_ref()
    }

    /// Returns what happened, for a reader; a program never branches on it.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Refusal::missing_option(&munus_wire::Text::new("--to")?).message().ends_with('.'));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        self.message.as_str()
    }

    /// Returns the facts of the refusal, by name: every value that varies.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_command(&munus_wire::Text::new("clam")?);
    /// assert_eq!(refusal.details()["command"], "clam");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn details(&self) -> &Map<String, Value> {
        &self.details
    }

    /// Returns what to do, as an instruction.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::missing_option(&munus_wire::Text::new("--to")?);
    /// assert_eq!(refusal.fix(), munus_wire::Reason::MissingOption.fix());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn fix(&self) -> &str {
        self.fix.as_str()
    }
}

/// The constructors of a refusal, one for each reason, each taking the values of the keys its reason declares, and of a key beyond them that it names.
///
/// One constructor for each reason, and not one that takes a reason and a map,
/// so that a refusal of a known reason cannot be made with other keys, and no
/// call can fail at run time over them. Each value is a [`Text`], which holds
/// at least one character, as every value of a declared key does. A key beyond
/// those a reason declares, as `recorded` of `id_conflict`, is one that every
/// reader accepts and none requires, so adding it breaks no reader.
impl Refusal {
    /// Returns the refusal of a line that called a path that no command of the tree has.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_command(&munus_wire::Text::new("clam take")?);
    /// assert_eq!(refusal.details()["command"], "clam take");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_command(command: &Text) -> Self {
        Self::new(Reason::UnknownCommand, &[command])
    }

    /// Returns the refusal of an option that the command does not take.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_option(&munus_wire::Text::new("--tto")?);
    /// assert_eq!(refusal.details()["option"], "--tto");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_option(option: &Text) -> Self {
        Self::new(Reason::UnknownOption, &[option])
    }

    /// Returns the refusal of a line that leaves out an option that the command requires.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::missing_option(&munus_wire::Text::new("--to")?);
    /// assert_eq!(refusal.details()["option"], "--to");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn missing_option(option: &Text) -> Self {
        Self::new(Reason::MissingOption, &[option])
    }

    /// Returns the refusal of an option's value that is not of the type the option takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Text};
    ///
    /// let refusal = Refusal::invalid_value(&Text::new("--copies")?, &Text::new("two")?, &Text::new("a whole number")?);
    /// assert_eq!(refusal.details()["expected"], "a whole number");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_value(option: &Text, value: &Text, expected: &Text) -> Self {
        Self::new(Reason::InvalidValue, &[option, value, expected])
    }

    /// Returns the refusal of a command called in a form that it does not take.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::invalid_usage(&munus_wire::Text::new("munus describe <name>")?);
    /// assert_eq!(refusal.details()["usage"], "munus describe <name>");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_usage(usage: &Text) -> Self {
        Self::new(Reason::InvalidUsage, &[usage])
    }

    /// Returns the refusal of a command called with `option`, as the line spells it, beside what
    /// its form does not take it with, such as `--wake` beside a list of addresses; `usage` is the
    /// form it takes then.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Text};
    ///
    /// let usage = Text::new("munus send [<to>…] --text <text>")?;
    /// let refusal = Refusal::invalid_usage_with(&usage, &Text::new("--wake")?);
    /// assert_eq!(refusal.details()["option"], "--wake");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_usage_with(usage: &Text, option: &Text) -> Self {
        Self::invalid_usage(usage).carrying("option", option.as_str())
    }

    /// Returns the refusal of a command called with more words than a line holds, `words`; `usage`
    /// is the form it takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Refusal, Text};
    ///
    /// let usage = Text::new("munus send [<to>…] --text <text>")?;
    /// let refusal = Refusal::invalid_usage_past_words(&usage, &Natural::from(64));
    /// assert_eq!(refusal.details()["words"], "64");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_usage_past_words(usage: &Text, words: &Natural) -> Self {
        Self::invalid_usage(usage).carrying("words", words.as_str())
    }

    /// Returns the refusal of a command called with a word longer than one of its line holds,
    /// `characters`; `usage` is the form it takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Refusal, Text};
    ///
    /// let usage = Text::new("munus describe [<key>] [<name>] [--version]")?;
    /// let refusal = Refusal::invalid_usage_past_characters(&usage, &Natural::from(128));
    /// assert_eq!(refusal.details()["characters"], "128");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_usage_past_characters(usage: &Text, characters: &Natural) -> Self {
        Self::invalid_usage(usage).carrying("characters", characters.as_str())
    }

    /// Returns the refusal of a `describe` whose name is neither a path of the tree nor a registered name.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::unknown_name(&munus_wire::Text::new("unknown_nam")?);
    /// assert_eq!(refusal.details()["name"], "unknown_nam");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn unknown_name(name: &Text) -> Self {
        Self::new(Reason::UnknownName, &[name])
    }

    /// Returns the refusal of a command that ran past the time its leaf allows; it declares no key.
    ///
    /// The output's `command` says which leaf, and the leaf's description says
    /// its limit. The output that carries it gives the same command, as it was
    /// called, as a literal next action.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::timed_out();
    /// assert_eq!(refusal.code(), Code::Transient);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn timed_out() -> Self {
        Self::new(Reason::TimedOut, &[])
    }

    /// Returns the refusal of a setting whose value the program does not take, from a variable such as `MUNUS_OUTPUT` or a settings file.
    ///
    /// The mend is in the caller's environment, so its fix names no command.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Refusal, Text};
    ///
    /// let refusal = Refusal::invalid_setting(&Text::new("MUNUS_OUTPUT")?, &Text::new("yaml")?, &Text::new("`json` or `text`")?);
    /// assert_eq!(refusal.details()["setting"], "MUNUS_OUTPUT");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn invalid_setting(setting: &Text, value: &Text, expected: &Text) -> Self {
        Self::new(Reason::InvalidSetting, &[setting, value, expected])
    }

    /// Returns the refusal of a fault of the program itself, so that it still prints its one line; it declares no key.
    ///
    /// Only the program's outermost writer makes it, never a leaf. No text of
    /// the fault enters its details, which could hold anything: the program
    /// writes its note on standard error.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// let refusal = Refusal::internal_error();
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert!(refusal.details().is_empty());
    /// ```
    #[must_use]
    pub fn internal_error() -> Self {
        Self::new(Reason::InternalError, &[])
    }
}

#[cfg(test)]
mod tests {
    use super::Code;
    use crate::ExitClass;

    /// Each code's description in the schema is its meaning.
    ///
    /// Scenario: the members of the schema derived from `Code`, beside `Code::ALL`.
    ///
    /// Expected behavior:
    /// - the members' descriptions are the codes' meanings, one for one and in
    ///   order.
    #[test]
    fn each_code_s_description_in_the_schema_is_its_meaning() {
        let schema = serde_json::to_value(schemars::schema_for!(Code)).unwrap();
        let described: Vec<&str> = schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|member| member["description"].as_str().unwrap())
            .collect();
        let meanings: Vec<&str> = Code::ALL.iter().map(|code| code.meaning()).collect();
        assert_eq!(described, meanings);
    }

    /// Each code sets its own exit class, and none sets success.
    ///
    /// Scenario: every code of `Code::ALL`, with the number of its exit class.
    ///
    /// Expected behavior:
    /// - the seven codes set the exit classes 1 to 7, in order;
    /// - no code sets the exit class `Success`.
    #[test]
    fn each_code_sets_its_own_exit_class_and_none_sets_success() {
        let numbers: Vec<u8> = Code::ALL
            .iter()
            .map(|code| code.exit_class().number())
            .collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6, 7]);
        assert!(
            Code::ALL
                .iter()
                .all(|code| code.exit_class() != ExitClass::Success)
        );
    }

    /// The seven codes are spelt in lower case with underscores, as their names.
    ///
    /// Scenario: `Code::ALL`, written as JSON as a list, and each code written alone.
    ///
    /// Expected behavior:
    /// - the list is written
    ///   `["generic","usage","not_found","refused","unauthenticated","invalid_input","transient"]`;
    /// - each code alone is written as the text of its name.
    #[test]
    fn the_seven_codes_are_spelt_in_lower_case_with_underscores_as_their_names() {
        let spelt = serde_json::to_string(&Code::ALL).unwrap();
        assert_eq!(
            spelt,
            r#"["generic","usage","not_found","refused","unauthenticated","invalid_input","transient"]"#
        );
        for code in Code::ALL {
            assert_eq!(serde_json::to_value(code).unwrap(), code.name());
        }
    }
}
