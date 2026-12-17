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
    /// The word of each of these is `fail`.
    Failed(Vec<String>),
    /// The run's result is not what this file holds, at each of these lines.
    Apart(String, Vec<String>),
    /// What munus's container said as it ended: its own exit, what happened, and its fix.
    Told(u8, String, String),
}

impl Ending {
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
            | Self::Failed(_)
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
            Self::Usage => "Run `cargo xtask a2a-kit`, which gives the tool its words",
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
                "Mend what serves the card of the agent that `MUNUS_A2A_ROOT` names at the root, on the port `MUNUS_A2A_PORT` gives"
            }
            Self::Credential(_) => {
                "Carry the kit's own credential in `tools/a2a-kit/src/shim.rs`, or take the one it was given out of its environment"
            }
            Self::NoReport(_) => {
                "Read the kit's own lines above: the kit failed, and says nothing of munus"
            }
            Self::NoResult(_) => {
                "Run it again. Where it has no result a second time, run it on the same machine from a checkout of `main`: a result there says that this munus is slow, which is the change's to mend, and none there says that the machine is. A skip whose reason is not the time is explained in `tools/a2a-kit/src/result/lists.rs`"
            }
            Self::Failed(_) => {
                "Mend munus: the kit's lines above say what each case sent and what it read"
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
            Self::Failed(cases) => {
                write!(formatter, "{} failed: {}", cases.len(), cases.join("; "))
            }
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

#[cfg(test)]
mod tests {
    use client::{Class, Transport};

    use super::Ending;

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
            Ending::Failed(vec![words()]),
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
    ///   failed and a result apart from the file exit 1, and each other exits 2;
    /// - no two have one fix;
    /// - `--write` is in the fix of the result apart from the file, and in no other's;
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
                &Ending::Failed(vec!["w".to_owned()]),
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
            [&Ending::Apart("w".to_owned(), vec!["w".to_owned()])]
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
    /// that was killed.
    ///
    /// Expected behavior:
    /// - the first is the ending the tool said, its exit and its fix kept, and munus's last five
    ///   lines after what happened;
    /// - the second is this machine's failure, with Docker's words;
    /// - the third is this machine's failure too.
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
        let failed = Ending::Failed(vec!["CORE-SEND-001 jsonrpc".to_owned()]);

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
