// SPDX-License-Identifier: Apache-2.0
//! What pytest's last line of counts says of a suite, which the stage holds
//! against what the suite holds.

/// What pytest's last line of counts says of a suite: how many tests it
/// holds, and how many of them it skipped and deselected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every test the suite holds: what ran, what was skipped and what was
    /// deselected.
    pub held: u64,
    /// The tests it skipped.
    pub skipped: u64,
    /// The tests it deselected.
    pub deselected: u64,
}

/// Returns the counts of pytest's last line of counts, such as `1 failed,
/// 451 passed, 1 skipped, 2 deselected in 3.21s`; `None` when it printed no
/// such line.
#[must_use]
pub fn counts(stdout: &str) -> Option<Counts> {
    stdout.lines().rev().find_map(|line| {
        let line = line.trim().trim_matches('=').trim();
        let (said, took) = line.rsplit_once(" in ")?;
        if !took.starts_with(|first: char| first.is_ascii_digit()) {
            return None;
        }
        let mut counted = Counts::default();
        if said == "no tests ran" {
            return Some(counted);
        }
        for part in said.split(", ") {
            let (number, word) = part.split_once(' ')?;
            let number: u64 = number.parse().ok()?;
            match word {
                "skipped" => counted.skipped += number,
                "deselected" => counted.deselected += number,
                "passed" | "failed" | "xfailed" | "xpassed" | "error" | "errors" => {}
                "warning" | "warnings" => continue,
                _ => return None,
            }
            counted.held += number;
        }
        Some(counted)
    })
}

#[cfg(test)]
mod tests {
    use super::{Counts, counts};

    /// pytest's last line of counts gives how many tests the suite holds, and
    /// how many it left out.
    ///
    /// Scenario: six outputs of pytest: 453 passed; a line between equal signs
    /// of 1 failed, 451 passed, 1 skipped, 2 deselected and 3 warnings; 128
    /// passed and 6 deselected, followed by a later line; no tests ran; a line
    /// of a model's own counts that is not pytest's; and nothing.
    ///
    /// Expected behavior:
    /// - 453 passed hold 453 tests, none left out;
    /// - the line between equal signs holds 455 tests, 1 skipped and 2
    ///   deselected;
    /// - 128 passed and 6 deselected hold 134 tests, 6 deselected, the later
    ///   line passed over;
    /// - no tests ran holds none;
    /// - the model's own line and the empty output give no counts.
    #[test]
    fn the_last_line_of_counts_gives_what_the_suite_holds_and_left_out() {
        let counted = |skipped, deselected, held| Counts {
            held,
            skipped,
            deselected,
        };

        assert_eq!(
            counts("....\n453 passed in 14.47s\n"),
            Some(counted(0, 0, 453))
        );
        assert_eq!(
            counts(
                "x\n= 1 failed, 451 passed, 1 skipped, 2 deselected, 3 warnings in 3.21s (0:00:03) =\n"
            ),
            Some(counted(1, 2, 455))
        );
        assert_eq!(
            counts("128 passed, 6 deselected in 4.07s\nextra: printed after\n"),
            Some(counted(0, 6, 134))
        );
        assert_eq!(counts("no tests ran in 0.01s\n"), Some(counted(0, 0, 0)));
        assert_eq!(counts("explored: 3 walks, 9 checked steps\n"), None);
        assert_eq!(counts(""), None);
    }
}
