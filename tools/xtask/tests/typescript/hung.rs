// SPDX-License-Identifier: Apache-2.0
//! A run of the member's suite that does not end within its bound, replayed from real runs. Each
//! of `cases/node/hung-*.txt` is what Node 26.15.1 did for a scratch member, each run started as
//! the stage starts it, in a process group of its own: the whole suite, then each test file alone,
//! by name, a line each, `ended <code>` or `cut` when it had not ended at a bound of 10 s, at which
//! its group was killed and no process of it was left.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use xtask::finding::Exit;
use xtask::system::{Ended, Invocation, Lock, Output, RunError, System};

use crate::fake::{Fake, Run, exits, tool_lines};
use crate::run::ALONE;
use crate::{Member, tree};

/// `hangs.test.ts`, which starts a `setInterval` beside its one passing test, between two files
/// that end: the suite and that file are cut, and the other two end.
const SECOND: &str = include_str!("cases/node/hung-second.txt");

/// The same file as `timer.test.ts`, the last of the three by name.
const LAST: &str = include_str!("cases/node/hung-last.txt");

/// Two files, each holding a lock of its run until the other file of the run holds none: the
/// suite is cut, and each file ends alone.
const TOGETHER: &str = include_str!("cases/node/hung-together.txt");

/// The fake machine, but for each run to a deadline whose command line holds one of `cut`: the
/// deadline comes first, and the run is cut having printed nothing. It keeps the time each run to
/// a deadline was given, by its command line.
struct Cutting {
    fake: Fake,
    cut: Vec<String>,
    given: Mutex<Vec<(String, Duration)>>,
}

impl System for Cutting {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        self.fake.run(invocation)
    }

    fn run_until(&self, invocation: &Invocation, deadline: Instant) -> Result<Ended, RunError> {
        let output = self.fake.run(invocation)?;
        let line = invocation.shown();
        if let Ok(mut given) = self.given.lock() {
            given.push((
                line.clone(),
                deadline.saturating_duration_since(self.fake.now()),
            ));
        }
        if self.cut.iter().any(|key| line.contains(key.as_str())) {
            Ok(Ended::Cut(Output::default()))
        } else {
            Ok(Ended::Exited(output))
        }
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        self.fake.read(path)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        self.fake.remove(path)
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        self.fake.write(path, text)
    }

    fn make_folder(&self, folder: &Path) -> Result<(), String> {
        self.fake.make_folder(folder)
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        self.fake.list(directory)
    }

    fn copy(&self, root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
        self.fake.copy(root, files, folder)
    }

    fn var(&self, name: &str) -> Option<String> {
        self.fake.var(name)
    }

    fn names(&self) -> Vec<String> {
        self.fake.names()
    }

    fn now(&self) -> Instant {
        self.fake.now()
    }
}

/// The fake tree with the member changed, its test files, and Node's runs as `recorded` says: each
/// run that ended, with its code; each that was cut, cut.
fn replayed(recorded: &str) -> Cutting {
    let tree = tree("M\0sdk/typescript/src/index.ts\0", Member::Held);
    let (fake, cut) = recorded
        .lines()
        .fold((tree, Vec::new()), |(fake, mut cut), line| {
            let (target, ended) = line.split_once(' ').unwrap_or((line, ""));
            let key = format!(" {target}");
            let code = (ended.strip_prefix("ended ")).and_then(|code| code.parse().ok());
            let fake = if let Some(code) = code {
                fake.answering(&key, exits(code, ""))
            } else {
                cut.push(key);
                fake
            };
            let fake = if target.contains('*') {
                fake
            } else {
                fake.with_file(&format!("/r/sdk/typescript/{target}"), "")
            };
            (fake, cut)
        });
    Cutting {
        fake,
        cut,
        given: Mutex::default(),
    }
}

/// What `verify --tests` printed over `machine`, and how it ended.
fn verified(machine: &Cutting) -> Run {
    let args = ["verify".to_owned(), "--tests".to_owned()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, machine, &mut out, &mut err);
    let lines = |bytes: Vec<u8>| {
        (String::from_utf8_lossy(&bytes).lines())
            .map(str::to_owned)
            .collect()
    };
    Run {
        exit,
        out: lines(out),
        err: lines(err),
    }
}

/// The time each run of Node to a deadline was given, in seconds, by what it ran: the suite's
/// pattern, or a file.
fn bounds(machine: &Cutting) -> Vec<(String, u64)> {
    let given = machine
        .given
        .lock()
        .map(|given| given.clone())
        .unwrap_or_default();
    (given.into_iter())
        .filter(|(line, _)| line.contains("node --test"))
        .map(|(line, left)| {
            let target = line.rsplit(' ').next().unwrap_or_default().to_owned();
            (target, left.as_secs())
        })
        .collect()
}

/// The runs of Node that the stage made, each by what it ran: the suite's pattern, or a file.
fn targets(machine: &Cutting) -> Vec<String> {
    (machine.fake.lines("node --test").iter())
        .filter_map(|line| line.rsplit(' ').next().map(str::to_owned))
        .collect()
}

/// A suite whose second file does not end alone fails as a tool that names that file, and the file
/// after it is not run.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; the run of its suite is cut
/// at its bound; run alone, `tests/ends.test.ts` ends, `tests/hangs.test.ts` is cut, and
/// `tests/later.test.ts` would end.
///
/// Expected behavior:
/// - `verify --tests` exits 2, with no finding;
/// - Node runs the suite, then `tests/ends.test.ts` and `tests/hangs.test.ts` alone, and nothing
///   more: the suite within 300 s, and each file within 120 s;
/// - the tool line says that the suite did not end within 300 s, that its file
///   `sdk/typescript/tests/hangs.test.ts` run alone did not end within 120 s, what keeps a file
///   running, and that the files after it were not tried.
#[test]
fn a_file_that_does_not_end_alone_is_named_and_the_files_after_it_are_not_tried() {
    let machine = replayed(SECOND);

    let run = verified(&machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        targets(&machine),
        [
            "tests/*.test.ts",
            "tests/ends.test.ts",
            "tests/hangs.test.ts"
        ]
    );
    assert_eq!(
        bounds(&machine),
        [
            ("tests/*.test.ts".to_owned(), 300),
            ("tests/ends.test.ts".to_owned(), 120),
            ("tests/hangs.test.ts".to_owned(), 120)
        ]
    );
    assert_eq!(
        tool_lines(&run.err)
            .iter()
            .map(|line| line.split(" — fix: ").next().unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            "tool `node` failed: The suite of `sdk/typescript` did not end within 300 s, and its file `sdk/typescript/tests/hangs.test.ts` run alone did not end within 120 s: something the file starts still runs, such as a timer, a server or a socket, and keeps its process alive. The files after it, in the order Node runs them, were not tried."
        ]
    );
    assert!(
        !(run.out.iter().chain(&run.err)).any(|line| line.starts_with('[')),
        "{:?}",
        run.out
    );
}

/// A suite whose last file does not end alone fails as a tool that names it, once each file before
/// it has ended alone.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; the run of its suite is cut
/// at its bound; run alone, `tests/ends.test.ts` and `tests/later.test.ts` end, and
/// `tests/timer.test.ts` is cut.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - Node runs the suite, then each of the three files alone, in that order;
/// - the one tool line names `sdk/typescript/tests/timer.test.ts` as the file that run alone did
///   not end within 120 s.
#[test]
fn the_last_file_that_does_not_end_alone_is_named_once_each_before_it_has_ended() {
    let machine = replayed(LAST);

    let run = verified(&machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        targets(&machine),
        [
            "tests/*.test.ts",
            "tests/ends.test.ts",
            "tests/later.test.ts",
            "tests/timer.test.ts"
        ]
    );
    let lines = tool_lines(&run.err);
    assert!(
        matches!(lines.as_slice(), [line] if line.contains("its file `sdk/typescript/tests/timer.test.ts` run alone did not end within 120 s")),
        "{lines:?}"
    );
}

/// A suite whose files each end alone, though together they did not, fails as a tool that says
/// so, and what the files share.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; the run of its suite is cut
/// at its bound; run alone, `tests/first.test.ts` and `tests/second.test.ts` each end.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - Node runs the suite, then each of the two files alone;
/// - the tool line says that the suite did not end within 300 s, though each of its 2 files ends
///   alone within 120 s, and that something the files share stays open or waits on another file.
#[test]
fn a_suite_whose_files_each_end_alone_says_that_together_they_do_not() {
    let machine = replayed(TOGETHER);

    let run = verified(&machine);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        targets(&machine),
        [
            "tests/*.test.ts",
            "tests/first.test.ts",
            "tests/second.test.ts"
        ]
    );
    assert_eq!(
        tool_lines(&run.err)
            .iter()
            .map(|line| line.split(" — fix: ").next().unwrap_or_default())
            .collect::<Vec<_>>(),
        [
            "tool `node` failed: The suite of `sdk/typescript` did not end within 300 s, though each of its 2 file(s) ends alone within 120 s: something the files share stays open, or waits on another file, such as a port, a lock, or a server one file leaves for the next."
        ]
    );
}

/// A case timed again alone whose run does not end within its bound gives no time alone, and keeps
/// the time of the suite's run.
///
/// Scenario: the member of `again`'s tests, whose case `a case past four seconds` took 4.50 s in
/// the suite's run; its run alone, which would report it at 0.50 s, is cut at its bound.
///
/// Expected behavior:
/// - the suite is run within 300 s, and the case alone once, within 120 s;
/// - `verify --tests` exits 1, with the one finding `TEST-027` at line 5 of `tests/slow.test.ts`,
///   which says 4.50 s in the run and 4.50 s alone, the time of the run kept.
#[test]
fn a_case_whose_run_alone_is_cut_keeps_the_time_of_the_suite_s_run() {
    let fast = ALONE.replace("time=\"4.504138\"", "time=\"0.504138\"");
    let machine = Cutting {
        fake: crate::again::slow(&fast),
        cut: vec!["--test-name-pattern".to_owned()],
        given: Mutex::default(),
    };

    let run = verified(&machine);

    assert_eq!(machine.fake.lines("--test-name-pattern").len(), 1);
    assert_eq!(
        bounds(&machine),
        [
            ("tests/*.test.ts".to_owned(), 300),
            ("tests/slow.test.ts".to_owned(), 120)
        ]
    );
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[TEST-027] sdk/typescript/tests/slow.test.ts:5: The test `a case past four seconds` took 4.50 s, and 4.50 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
        ]
    );
}
