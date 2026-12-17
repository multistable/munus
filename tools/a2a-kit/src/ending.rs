// SPDX-License-Identifier: Apache-2.0
//! How a run ends where it is not clean: what happened, whose it is to mend, and how, each said
//! where it is known. The tool's last line is an ending, as `cargo xtask` writes a finding, and
//! its exit says which of the two it is: a finding, or a tool that failed. `cargo xtask a2a-kit`
//! reads both and judges neither.
//!
//! An ending that slowness causes has no result, since a slow machine and a slow munus look the
//! same from inside a run: its fix is the one comparison that tells them apart.

use std::fmt;

use client::{Class, Transport};

use crate::result::UNTESTED;

/// What the tool's every line of its own opens with, by which they are found among others'.
pub const OPENS: &str = "a2a-kit: ";

/// Separates what happened from what to do, as `cargo xtask` does in each line it prints.
pub const FIX: &str = " — fix: ";

/// The most of munus's last lines that an ending repeats.
const LAST: usize = 5;

/// One way a run ends that is not clean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The tool was given words it does not take.
    Usage,
    /// No container runtime answers.
    NoRuntime,
    /// A service the run needs failed it, at the step these words name: an image's registry, the
    /// kit's archive, or the package index.
    Service(String),
    /// The kit's archive has this digest, and not the pinned one.
    Digest(String),
    /// The build in its container failed.
    Build(String),
    /// A step on this machine failed: a file, a port, or a program that did not start.
    Machine(String),
    /// munus ended before it served, or did not start.
    Unserved(String),
    /// munus ended during the run, or failed the agent that answers the kit's scenarios.
    Stopped(String),
    /// munus served no card at its root for as long as the kit waits for one.
    NoCard,
    /// The kit sent a credential of its own, in the header of this name.
    Credential(String),
    /// The kit wrote no report that can be read.
    NoReport(String),
    /// Too little came in time, or for a reason not known, for the run to say anything of munus.
    NoResult(String),
    /// The word of each of the first is `fail`, the kit having failed one at least; each of the
    /// second the kit skipped for a reason that nothing explains.
    Failed(Vec<String>, Vec<String>),
    /// The kit tests none of the first, by its own list, and no test of ours is named for it; each
    /// of the second it skipped for a reason that nothing explains.
    Untested(Vec<String>, Vec<String>),
    /// The run's result is not what this file holds, at each of these lines.
    Apart(String, Vec<String>),
    /// What munus's container said as it ended: its own exit, what happened, and its fix.
    Told(u8, String, String),
}

impl Ending {
    /// Returns the ending of a run whose kit ended, by what reads `fail` in its result, `failed`,
    /// and what it `skipped` for a reason that nothing explains, each with its reason; none where
    /// there is neither. A finding outranks a run with no result, so a skip is the ending only
    /// where nothing failed, and is named beside what did.
    #[must_use]
    pub fn judged(failed: Vec<String>, skipped: Vec<String>) -> Option<Self> {
        if failed.iter().any(|one| !one.ends_with(UNTESTED)) {
            Some(Self::Failed(failed, skipped))
        } else if !failed.is_empty() {
            Some(Self::Untested(failed, skipped))
        } else if !skipped.is_empty() {
            Some(Self::NoResult(unexplained(&skipped)))
        } else {
            None
        }
    }

    /// Returns the ending of a run whose agent munus failed, by a failure of `class` that says
    /// `said`: no result where munus gave no whole answer in the call's time, and else munus's to
    /// mend.
    #[must_use]
    pub fn failing(class: &Class, said: &dyn fmt::Display) -> Self {
        if matches!(class, Class::Transport(Transport::Late)) {
            Self::NoResult("munus gave the agent that answers the kit's scenarios no whole answer within a call's time".to_owned())
        } else {
            Self::Stopped(format!(
                "munus failed the agent that answers the kit's scenarios: {said}"
            ))
        }
    }

    /// Returns how munus's container ended, by its exit, `code`, which reads `status`, and its
    /// `log`: the ending its last line of the tool's own says, with munus's last words, or this
    /// machine's failure where it says none.
    #[must_use]
    pub fn told(code: Option<i32>, status: &str, log: &str) -> Self {
        let munus: Vec<&str> = log
            .lines()
            .filter(|line| !line.starts_with(OPENS))
            .collect();
        let last = munus
            .get(munus.len().saturating_sub(LAST)..)
            .unwrap_or_default()
            .join(" ");
        let words = if last.is_empty() {
            String::new()
        } else {
            format!("; its last words: {last}")
        };
        let said = (log.lines().rev())
            .find_map(|line| line.strip_prefix(OPENS)?.split_once(FIX))
            .zip(
                code.and_then(|code| u8::try_from(code).ok())
                    .filter(|exit| matches!(exit, 1 | 2)),
            );
        match said {
            Some(((what, fix), exit)) => Self::Told(exit, format!("{what}{words}"), fix.to_owned()),
            None => Self::Machine(format!("munus's container ended, {status}{words}")),
        }
    }

    /// Returns the ending with each call the shim cut, `cuts`, where the run has no result or
    /// munus's container said as much.
    #[must_use]
    pub fn slowed(mut self, cuts: &[&str]) -> Self {
        if let Self::NoResult(words) | Self::Told(2, words, _) = &mut self {
            for cut in cuts {
                words.push_str("; ");
                words.push_str(cut);
            }
        }
        self
    }

    /// Returns the exit that says whose the ending is: 1 for a finding of munus's or of its
    /// result's file, 2 for a tool that failed or a run with no result.
    #[must_use]
    pub const fn exit(&self) -> u8 {
        match self {
            Self::Unserved(_)
            | Self::Stopped(_)
            | Self::NoCard
            | Self::Failed(..)
            | Self::Untested(..)
            | Self::Apart(..) => 1,
            Self::Usage
            | Self::NoRuntime
            | Self::Service(_)
            | Self::Digest(_)
            | Self::Build(_)
            | Self::Machine(_)
            | Self::Credential(_)
            | Self::NoReport(_)
            | Self::NoResult(_) => 2,
            Self::Told(exit, ..) => *exit,
        }
    }

    /// Returns what to do about it.
    #[must_use]
    pub fn fix(&self) -> &str {
        match self {
            Self::Usage => {
                "Run `cargo xtask a2a-kit`, which gives the tool its words, with `--write` or with `--munus <path>` and never both: the file is written from the workspace's own munus"
            }
            Self::NoRuntime => {
                "Install Docker (https://docs.docker.com/get-docker/) or another runtime that answers to `docker`, start it, and run again"
            }
            Self::Service(_) => {
                "Run it again once that service answers: nothing of munus is to mend"
            }
            Self::Digest(_) => {
                "Do not run that archive. Where the kit is meant to move, change `COMMIT` and `DIGEST` of `tools/a2a-kit/src/run.rs` in a pull request, with the result's diff"
            }
            Self::Build(_) => {
                "Read the build's lines above: a compile error is the change's to mend, and a registry that did not answer is run again"
            }
            Self::Machine(_) => "Mend what the words name on this machine, and run it again",
            Self::Unserved(_) => {
                "Start the same program with `munus serve`, and mend what it says; `--munus` takes a Linux program for this machine's processor"
            }
            Self::Stopped(_) => {
                "Mend what munus's last words say; its whole log is `munus.log` in the run's folder, `target/xtask/a2a-kit`"
            }
            Self::NoCard => {
                "Where munus never said that it is ready, start the same program with `munus serve`, and mend what keeps it; else mend what serves the card of the agent that `MUNUS_A2A_ROOT` names at the root, on the port `MUNUS_A2A_PORT` gives"
            }
            Self::Credential(_) => {
                "Carry the kit's own credential in `tools/a2a-kit/src/shim.rs`, or take the one it was given out of its environment"
            }
            Self::NoReport(_) => {
                "Read the kit's own lines above: the kit failed, and says nothing of munus"
            }
            Self::NoResult(_) => {
                "Run it again, since an answer may have come late. Where answers come late again, run it on the same machine from a commit whose run had a result, `main`'s for a change and the last release's for a release: a result there says that this munus is slow, which is the change's to mend, and none there says that the machine is. A skip that comes back with the same answer from munus is munus's to mend; only one that munus is right to cause is explained, in `tools/a2a-kit/src/result/lists.rs`"
            }
            Self::Failed(..) => {
                "Mend munus: the kit's lines above say what each case sent and what it read"
            }
            Self::Untested(..) => {
                "Name the test of ours that proves each, or why it does not apply, in `OURS` of `tools/a2a-kit/src/result/lists.rs`"
            }
            Self::Apart(..) => {
                "Where the change is meant, run `cargo xtask a2a-kit --write`, which writes the file; its diff is judged in the pull request"
            }
            Self::Told(_, _, fix) => fix,
        }
    }
}

impl fmt::Display for Ending {
    /// Writes the tool's last line: what opens its lines, what happened, and the fix.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(OPENS)?;
        match self {
            Self::Usage => formatter.write_str(
                "the words are `run|write <repo> <folder> <file>`, `run <repo> <folder> <file> --munus <program>`, `serve <munus>`, or `read <folder> <file> [--write]`",
            ),
            Self::NoRuntime => formatter.write_str(
                "the kit runs only in a container, never on this machine itself, and no container runtime answers `docker version`",
            ),
            Self::Digest(came) => write!(
                formatter,
                "the kit's archive has the digest {came}, not the pinned one"
            ),
            Self::Service(words)
            | Self::Build(words)
            | Self::Machine(words)
            | Self::Unserved(words)
            | Self::Stopped(words)
            | Self::Told(_, words, _) => formatter.write_str(words),
            Self::NoCard => formatter.write_str("munus runs and served no card for two minutes"),
            Self::Credential(name) => write!(
                formatter,
                "the kit sent a credential of its own, `{name}`, which the shim never forwards"
            ),
            Self::NoReport(words) => write!(formatter, "the kit wrote no report: {words}"),
            Self::NoResult(words) => write!(formatter, "the run has no result: {words}"),
            Self::Failed(cases, skipped) => write!(
                formatter,
                "{} failed: {}{}",
                cases.len(),
                cases.join("; "),
                beside(skipped)
            ),
            Self::Untested(cases, skipped) => write!(
                formatter,
                "{} proved by no test: {}{}",
                cases.len(),
                cases.join("; "),
                beside(skipped)
            ),
            Self::Apart(file, lines) => {
                let shown: Vec<&str> = lines.iter().take(40).map(String::as_str).collect();
                write!(
                    formatter,
                    "the run's result is not `{file}`, {} line(s) apart: {}",
                    lines.len(),
                    shown.join(" | ")
                )
            }
        }?;
        write!(formatter, "{FIX}{}", self.fix())
    }
}

/// Returns the words of the cases the kit `skipped` for a reason that nothing explains.
fn unexplained(skipped: &[String]) -> String {
    format!(
        "the kit skipped {} case(s) for a reason that is neither the card's nor a known one: {}",
        skipped.len(),
        skipped.join("; ")
    )
}

/// Returns the same, as it follows what failed, or nothing where the kit `skipped` none such.
fn beside(skipped: &[String]) -> String {
    if skipped.is_empty() {
        String::new()
    } else {
        format!("; and beside them {}", unexplained(skipped))
    }
}

#[cfg(test)]
mod tests {
    use client::{Class, Transport};

    use super::{Ending, UNTESTED};

    /// Returns every ending, one of each kind, but the one munus's container tells.
    fn every() -> Vec<Ending> {
        let words = || "w".to_owned();
        vec![
            Ending::Usage,
            Ending::NoRuntime,
            Ending::Service(words()),
            Ending::Digest(words()),
            Ending::Build(words()),
            Ending::Machine(words()),
            Ending::Unserved(words()),
            Ending::Stopped(words()),
            Ending::NoCard,
            Ending::Credential(words()),
            Ending::NoReport(words()),
            Ending::NoResult(words()),
            Ending::Failed(vec![words()], vec![words()]),
            Ending::Untested(vec![words()], vec![words()]),
            Ending::Apart(words(), vec![words()]),
        ]
    }

    /// Each ending has its exit and a fix of its own, and `--write` is told where the file is apart
    /// and nowhere else.
    ///
    /// Scenario: every ending of a run, one of each kind.
    ///
    /// Expected behavior:
    /// - a munus that ended before it served or during the run, that served no card, a case that
    ///   failed, a requirement with no test and a result apart from the file exit 1, and each
    ///   other exits 2;
    /// - no two have one fix;
    /// - `--write` is in the fix of the result apart from the file, and of words the tool does not
    ///   take, and in no other's;
    /// - each is written as one line: `a2a-kit: `, its words, ` — fix: ` and its fix.
    #[test]
    fn each_ending_has_its_exit_and_its_fix() {
        let endings = every();

        let findings: Vec<&Ending> = endings.iter().filter(|one| one.exit() == 1).collect();
        let written: Vec<&Ending> = (endings.iter())
            .filter(|one| one.fix().contains("--write"))
            .collect();
        let mut fixes: Vec<&str> = endings.iter().map(Ending::fix).collect();
        fixes.sort_unstable();
        fixes.dedup();

        assert_eq!(
            findings,
            [
                &Ending::Unserved("w".to_owned()),
                &Ending::Stopped("w".to_owned()),
                &Ending::NoCard,
                &Ending::Failed(vec!["w".to_owned()], vec!["w".to_owned()]),
                &Ending::Untested(vec!["w".to_owned()], vec!["w".to_owned()]),
                &Ending::Apart("w".to_owned(), vec!["w".to_owned()]),
            ]
        );
        assert!(
            (endings.iter().filter(|one| one.exit() != 1)).all(|one| one.exit() == 2),
            "no exit but 1 and 2"
        );
        assert_eq!(fixes.len(), endings.len());
        assert_eq!(
            written,
            [
                &Ending::Usage,
                &Ending::Apart("w".to_owned(), vec!["w".to_owned()])
            ]
        );
        for one in &endings {
            let line = one.to_string();
            let (what, fix) = line.split_once(" — fix: ").unwrap_or_default();
            assert!(
                what.starts_with("a2a-kit: ") && !line.contains('\n'),
                "{line}"
            );
            assert_eq!(fix, one.fix());
        }
    }

    /// A finding outranks a run with no result: what failed is the ending, and what the kit skipped
    /// unexplained is named beside it.
    ///
    /// Scenario: five results, by what reads `fail` and what was skipped for a reason that nothing
    /// explains: a case the kit failed and a skip; a requirement with no test, the kit's or ours,
    /// and a skip; a case the kit failed, beside a requirement with no test; a skip alone; and
    /// neither.
    ///
    /// Expected behavior:
    /// - the first is a finding of munus's that names the case, then the skip;
    /// - the second is a finding whose fix is our list, and names both too;
    /// - the third is a finding of munus's that names both;
    /// - the fourth has no result, and the fifth no ending.
    #[test]
    fn what_failed_outranks_what_was_skipped_unexplained() {
        let failed = || "CORE-SEND-001 jsonrpc: the kit's test failed".to_owned();
        let untested = || format!("NEW-001 jsonrpc: {UNTESTED}");
        let skipped = || "STREAM-SUB-001 jsonrpc: munus answered 500".to_owned();
        let said = |failed: Vec<String>, skipped: Vec<String>| {
            Ending::judged(failed, skipped).map_or_default(|ending| {
                (ending.exit(), ending.to_string(), ending.fix().to_owned())
            })
        };

        let (exit, line, fix) = said(vec![failed()], vec![skipped()]);
        assert_eq!(exit, 1);
        assert!(line.starts_with("a2a-kit: 1 failed: CORE-SEND-001 jsonrpc: the kit's test failed; and beside them the kit skipped 1 case(s) for a reason that is neither the card's nor a known one: STREAM-SUB-001 jsonrpc: munus answered 500 — fix: "), "{line}");
        assert!(fix.starts_with("Mend munus"), "{fix}");

        let (exit, line, fix) = said(vec![untested()], vec![skipped()]);
        assert_eq!(exit, 1);
        assert!(
            line.contains("NEW-001") && line.contains("STREAM-SUB-001"),
            "{line}"
        );
        assert!(fix.contains("`OURS`"), "{fix}");

        let both = vec![failed(), untested()];
        assert_eq!(
            Ending::judged(both.clone(), Vec::new()),
            Some(Ending::Failed(both, Vec::new()))
        );
        assert!(matches!(
            Ending::judged(Vec::new(), vec![skipped()]),
            Some(Ending::NoResult(words)) if words.ends_with(&skipped())
        ));
        assert_eq!(Ending::judged(Vec::new(), Vec::new()), None);
    }

    /// A munus that gave its agent no whole answer in a call's time leaves the run with no result,
    /// and one that failed it otherwise is a finding.
    ///
    /// Scenario: a call of the agent's that came late, one whose connection dropped, and one that
    /// munus did not take the token of.
    ///
    /// Expected behavior:
    /// - the first is no result, at the exit 2;
    /// - each other is munus's, with what the client said.
    #[test]
    fn a_late_answer_is_no_result_and_a_failed_call_is_munus_s() {
        let late = Ending::failing(&Class::Transport(Transport::Late), &"late");

        assert_eq!(
            late,
            Ending::NoResult("munus gave the agent that answers the kit's scenarios no whole answer within a call's time".to_owned())
        );
        assert_eq!(late.exit(), 2);
        for class in [Class::Transport(Transport::Dropped), Class::Unauthenticated] {
            assert_eq!(
                Ending::failing(&class, &"dropped"),
                Ending::Stopped(
                    "munus failed the agent that answers the kit's scenarios: dropped".to_owned()
                )
            );
        }
    }

    /// What munus's container said as it ended is the run's ending, with munus's last words, and a
    /// container that said nothing is this machine's failure.
    ///
    /// Scenario: the log of a container whose munus wrote six lines and ended, and the tool beside
    /// it one line of a call cut and its ending, at the exit 1; then the log of a container that
    /// Docker did not start, at the exit 125; then the first log at the exit 137, as of a container
    /// that was killed; then the log of one whose agent was answered late, at the exit 2.
    ///
    /// Expected behavior:
    /// - the first is the ending the tool said, its exit and its fix kept, and munus's last five
    ///   lines after what happened;
    /// - the second is this machine's failure, with Docker's words;
    /// - the third is this machine's failure too;
    /// - the fourth is a run with no result, at the exit 2, and no finding.
    #[test]
    fn what_munus_s_container_said_is_the_run_s_ending() {
        let munus = "one\ntwo\nthree\nfour\nfive\nthe store cannot be opened\n";
        let log = format!(
            "{munus}a2a-kit: `POST /` had no answer from munus for 60 s, and was cut\n{}\n",
            Ending::Unserved("munus ended before it served, exit status: 1".to_owned())
        );

        let told = Ending::told(Some(1), "exit status: 1", &log);
        let docker = Ending::told(Some(125), "exit status: 125", "docker: no such image\n");
        let killed = Ending::told(Some(137), "exit status: 137", &log);

        assert_eq!(
            told,
            Ending::Told(
                1,
                "munus ended before it served, exit status: 1; its last words: two three four five the store cannot be opened".to_owned(),
                Ending::Unserved(String::new()).fix().to_owned()
            )
        );
        assert_eq!(told.exit(), 1);
        let late = Ending::NoResult("late".to_owned());
        assert_eq!(
            Ending::told(Some(2), "exit status: 2", &format!("{late}\n")),
            Ending::Told(
                2,
                "the run has no result: late".to_owned(),
                late.fix().to_owned()
            )
        );
        assert_eq!(
            docker,
            Ending::Machine(
                "munus's container ended, exit status: 125; its last words: docker: no such image"
                    .to_owned()
            )
        );
        assert_eq!(
            killed,
            Ending::Machine(
                "munus's container ended, exit status: 137; its last words: two three four five the store cannot be opened"
                    .to_owned()
            )
        );
    }

    /// A run with no result names each call the shim cut, and a finding names none.
    ///
    /// Scenario: one call cut, and three endings: a run with no result, the same as munus's
    /// container told it, and a case that failed.
    ///
    /// Expected behavior:
    /// - the first two say the call after their own words;
    /// - the third is as it was.
    #[test]
    fn a_run_with_no_result_names_each_call_the_shim_cut() {
        let cuts = ["`POST /` had no answer from munus for 60 s, and was cut"];
        let late = "late; `POST /` had no answer from munus for 60 s, and was cut".to_owned();
        let failed = Ending::Failed(vec!["CORE-SEND-001 jsonrpc".to_owned()], Vec::new());

        assert_eq!(
            Ending::NoResult("late".to_owned()).slowed(&cuts),
            Ending::NoResult(late.clone())
        );
        assert_eq!(
            Ending::Told(2, "late".to_owned(), "wait".to_owned()).slowed(&cuts),
            Ending::Told(2, late, "wait".to_owned())
        );
        assert_eq!(failed.clone().slowed(&cuts), failed);
    }
}
