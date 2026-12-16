// SPDX-License-Identifier: Apache-2.0
//! The lines of §6.7 that the space's owner sets, by their names, the form each one's value
//! takes, and how a value is written: the one list that a `rule` that sets lines is read by, and
//! that a server's settings, `charter.limits`, and the chart's values are checked against.
//!
//! A value is written as its line's form says: a count, `20`; a count in a window, `30/1h`; a
//! length, `24h`; or a share, `1/2`. A length, and a window, is a whole number of a unit, `s`,
//! `m`, `h` or `d`, at least a second. A count fits 32 bits. A share is a part of a whole, the
//! whole never 0 and the part never more than it.
//!
//! The lines that no admission reads, those by the clock and the spend on wakes, are named apart
//! ([`UNENFORCED_LINES`]): §6.7 names them, and nothing enforces another value of them yet.

/// The form of a line's value (§6.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineForm {
    /// A count: how deep, how many, how often, as `20`.
    Count,
    /// A count in a window of a length, as `30/1h`.
    PerWindow,
    /// A length of time, as `24h`.
    Length,
    /// A share of a whole, as `1/2`.
    Share,
}

impl LineForm {
    /// Returns what a value of the form is, in words, with an example.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::LineForm;
    ///
    /// assert_eq!(LineForm::PerWindow.words(), "a count in a window, as `20/24h`");
    /// ```
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Count => "a count, as `20`",
            Self::PerWindow => "a count in a window, as `20/24h`",
            Self::Length => "a length, as `24h`",
            Self::Share => "a share, as `1/2`",
        }
    }
}

/// Each line of §6.7 that the space's owner may set, by its name, with the form of its value, in
/// §6.7's order. The rows `open tasks` and `wakes` are set by the names of their parts:
/// `unattended`, `gated` and `share`; `wakes`, `fold` and `wakes share`.
///
/// # Examples
///
/// ```
/// use munus_wire::{LINES, LineForm};
///
/// assert!(LINES.contains(&("limit for a pair", LineForm::PerWindow)));
/// assert_eq!(LINES.len(), 12);
/// ```
pub const LINES: [(&str, LineForm); 12] = [
    ("hops", LineForm::Count),
    ("repeats", LineForm::Length),
    ("rate", LineForm::PerWindow),
    ("burst", LineForm::PerWindow),
    ("limit for a pair", LineForm::PerWindow),
    ("unattended", LineForm::Count),
    ("gated", LineForm::Count),
    ("share", LineForm::Share),
    ("selections", LineForm::Count),
    ("wakes", LineForm::Count),
    ("fold", LineForm::Length),
    ("wakes share", LineForm::Share),
];

/// The lines of §6.7 that no admission reads, those by the clock and the spend on wakes, which
/// no owner sets yet: a value of one is refused, in these words, [`UNENFORCED`].
pub const UNENFORCED_LINES: [&str; 5] = [
    "showings",
    "releases",
    "turns",
    "taken, not fetched",
    "spend on wakes",
];

/// The words a line of [`UNENFORCED_LINES`] is refused in.
pub const UNENFORCED: &str =
    "a line that nothing enforces yet: one by the clock, or the spend on wakes";

/// The pattern a line's value is written in, whatever its form, for a schema: digits, then a
/// unit, or a `/` and digits with or without a unit. Its numbers' bounds are [`LineValue::read`]'s.
pub const LINE_VALUE_PATTERN: &str = "^[0-9]{1,20}([smhd]|/[0-9]{1,20}[smhd]?)?$";

/// Returns the form of the line §6.7 names `name`, where an owner may set it.
///
/// # Examples
///
/// ```
/// use munus_wire::{LineForm, line_form};
///
/// assert_eq!(line_form("rate"), Some(LineForm::PerWindow));
/// assert_eq!(line_form("turns"), None);
/// ```
#[must_use]
pub fn line_form(name: &str) -> Option<LineForm> {
    LINES
        .iter()
        .find(|(line, _)| *line == name)
        .map(|(_, form)| *form)
}

/// A line's value, as it is written, read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineValue {
    /// A count.
    Count(u32),
    /// A count in a window of a number of seconds.
    PerWindow {
        /// The count.
        count: u32,
        /// The window, in seconds, at least one.
        window: u64,
    },
    /// A length, in seconds, at least one.
    Length(u64),
    /// A share: `parts` of `of`, `of` never 0 and `parts` never more than it.
    Share {
        /// Its parts.
        parts: u64,
        /// The whole.
        of: u64,
    },
}

impl LineValue {
    /// Returns the value `text` writes, where it writes one of the four forms.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::LineValue;
    ///
    /// assert_eq!(LineValue::read("20"), Some(LineValue::Count(20)));
    /// assert_eq!(LineValue::read("30/1h"), Some(LineValue::PerWindow { count: 30, window: 3_600 }));
    /// assert_eq!(LineValue::read("24h"), Some(LineValue::Length(86_400)));
    /// assert_eq!(LineValue::read("1/2"), Some(LineValue::Share { parts: 1, of: 2 }));
    /// assert_eq!(LineValue::read("3/2"), None);
    /// assert_eq!(LineValue::read("0s"), None);
    /// ```
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        if let Some((before, after)) = text.split_once('/') {
            let count = number(before)?;
            if let Some(window) = length(after) {
                return Some(Self::PerWindow {
                    count: u32::try_from(count).ok()?,
                    window,
                });
            }
            let of = number(after)?;
            return (of != 0 && count <= of).then_some(Self::Share { parts: count, of });
        }
        if let Some(seconds) = length(text) {
            return Some(Self::Length(seconds));
        }
        number(text)
            .and_then(|count| u32::try_from(count).ok())
            .map(Self::Count)
    }

    /// Returns its form.
    #[must_use]
    pub const fn form(self) -> LineForm {
        match self {
            Self::Count(_) => LineForm::Count,
            Self::PerWindow { .. } => LineForm::PerWindow,
            Self::Length(_) => LineForm::Length,
            Self::Share { .. } => LineForm::Share,
        }
    }
}

/// Returns the whole number `text` writes in decimal digits alone, where it fits 64 bits.
fn number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Returns the seconds `text` writes as a whole number and a unit, where they are at least one.
fn length(text: &str) -> Option<u64> {
    let unit = match text.as_bytes().last()? {
        b's' => 1,
        b'm' => 60,
        b'h' => 3_600,
        b'd' => 86_400,
        _ => return None,
    };
    let seconds = number(text.get(..text.len() - 1)?)?.checked_mul(unit)?;
    (seconds > 0).then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::{LINE_VALUE_PATTERN, LINES, LineForm, LineValue, UNENFORCED_LINES, line_form};

    /// Each form reads its value, and a value of no form is none.
    ///
    /// Scenario: each of the four forms, with every unit; then a value with nothing after its
    /// `/`, a share of a whole 0 or past it, a length of no time, a unit no form takes, a count
    /// past 32 bits, a sign and a point.
    ///
    /// Expected behavior:
    /// - each form is read as its value, a window and a length in seconds;
    /// - each of the others is none.
    #[test]
    fn each_form_reads_its_value_and_a_value_of_no_form_is_none() {
        assert_eq!(LineValue::read("0"), Some(LineValue::Count(0)));
        assert_eq!(
            LineValue::read("4294967295"),
            Some(LineValue::Count(u32::MAX))
        );
        for (text, window) in [
            ("2/30s", 30),
            ("2/5m", 300),
            ("2/1h", 3_600),
            ("2/2d", 172_800),
        ] {
            assert_eq!(
                LineValue::read(text),
                Some(LineValue::PerWindow { count: 2, window }),
                "{text}"
            );
        }
        assert_eq!(LineValue::read("15m"), Some(LineValue::Length(900)));
        assert_eq!(
            LineValue::read("50/100"),
            Some(LineValue::Share { parts: 50, of: 100 })
        );
        assert_eq!(
            LineValue::read("0/1"),
            Some(LineValue::Share { parts: 0, of: 1 })
        );
        for text in [
            "",
            "20/",
            "/2",
            "1/0",
            "3/2",
            "0s",
            "2/0h",
            "1y",
            "4294967296",
            "-1",
            "+1",
            "1.5",
            "2 /1h",
            "h",
            "1/2/3",
        ] {
            assert_eq!(LineValue::read(text), None, "{text}");
        }
    }

    /// The lines an owner sets and those nothing enforces are apart, each named once.
    ///
    /// Scenario: each line of [`UNENFORCED_LINES`] and of [`LINES`], by its name.
    ///
    /// Expected behavior:
    /// - no line of [`UNENFORCED_LINES`] has a form;
    /// - each line of [`LINES`] is named once, its form found by its name;
    /// - the schemas' pattern binds a whole value.
    #[test]
    fn the_lines_an_owner_sets_and_those_nothing_enforces_are_apart() {
        for line in UNENFORCED_LINES {
            assert_eq!(line_form(line), None, "{line}");
        }
        for (k, (line, form)) in LINES.iter().enumerate() {
            assert!(
                !LINES[..k].iter().any(|(before, _)| before == line),
                "{line}"
            );
            assert_eq!(line_form(line), Some(*form));
        }
        let pattern = LINE_VALUE_PATTERN;
        assert!(pattern.starts_with('^') && pattern.ends_with('$'));
        assert_eq!(LineForm::Count.words(), "a count, as `20`");
    }
}
