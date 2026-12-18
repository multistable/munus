// SPDX-License-Identifier: Apache-2.0
//! What a program that ran left behind: how it ended, and what it printed.

/// Holds what a program that ran left behind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// The exit code; `None` when a signal ended the program.
    pub code: Option<i32>,
    /// The signal that ended the program, where one did.
    pub signal: Option<i32>,
    /// Its standard output, decoded as UTF-8 with replacement.
    pub stdout: String,
    /// Its standard error, decoded the same way.
    pub stderr: String,
}

impl Output {
    /// Returns whether the program exited with code 0.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.code == Some(0)
    }

    /// Returns what a tool last said: the last line of standard error that
    /// opens with `error`, else its last line with text, else standard
    /// output's last line with text.
    #[must_use]
    pub fn last_words(&self) -> String {
        let last = |text: &str, wanted: fn(&str) -> bool| {
            text.lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty() && wanted(line))
                .map(str::to_owned)
        };
        last(&self.stderr, |line| line.starts_with("error"))
            .or_else(|| last(&self.stderr, |_| true))
            .or_else(|| last(&self.stdout, |_| true))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::Output;

    /// A tool's last words are the last line of standard error that opens with
    /// `error`.
    ///
    /// Scenario: a program that exits 101, with a line on standard output, and
    /// on standard error a first line, a line
    /// ``error: no such command: `nextest` ``, an empty line and a later line
    /// of help.
    ///
    /// Expected behavior:
    /// - its last words are ``error: no such command: `nextest` ``, and not the
    ///   later line of help.
    #[test]
    fn the_last_words_are_the_last_line_with_text() {
        let output = Output {
            code: Some(101),
            signal: None,
            stdout: "out\n".to_owned(),
            stderr: "first\nerror: no such command: `nextest`\n\nhelp: find a package\n".to_owned(),
        };

        assert_eq!(output.last_words(), "error: no such command: `nextest`");
    }

    /// With nothing on standard error, a tool's last words are standard
    /// output's last line with text.
    ///
    /// Scenario: a program that exits 1, with the one line `only here` on
    /// standard output and nothing on standard error.
    ///
    /// Expected behavior:
    /// - its last words are `only here`.
    #[test]
    fn with_no_standard_error_the_last_words_come_from_standard_output() {
        let output = Output {
            code: Some(1),
            signal: None,
            stdout: "only here\n".to_owned(),
            stderr: String::new(),
        };

        assert_eq!(output.last_words(), "only here");
    }
}
