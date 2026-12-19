// SPDX-License-Identifier: Apache-2.0
//! The kit's journeys against the program's own crates, in process, through the driver of
//! `journeys/driver.rs`; a pull made before its take, through the same driver; and the kit's
//! scoreboard, `kit.line.txt` and `kit.line.json` in `snapshots/`, held both ways: a journey that
//! stops holding fails, and so does one that newly holds until the scoreboard is written again. The
//! scoreboard's runs in process are made through the paired driver of `journeys/driver/paired.rs`,
//! which compares each answer as the kit reads it through the wire's words and as the kernel's, and
//! the two ledgers; a difference it finds fails the scoreboard too, and its own test holds that
//! each run comes to what it comes to through the in-process driver alone. A run that breaks, in
//! either tier, fails the scoreboard, which is never written over it. Its runs through a running
//! munus are made through the driver of `journeys/driver/http.rs`, which starts the built program
//! for each run and calls it over HTTP through the client; a run that holds in one tier and breaks
//! in the other fails the scoreboard, as does a cursor's kept position or an act's outcome that
//! differs between them, and a run not built through a running munus at a step, or for a reason,
//! the kit does not declare (`scoreboard::DECLARED`); one not built at a declared step is written
//! in the scoreboard with the step and its reason. The floors the scoreboard reports are read from
//! their files, `spec/passed.txt`, `spec/machine-passed.txt` and the folder `spec/vectors`, so a
//! change to any of them is a change to the scoreboard; the first rung's part of the machine's
//! floor is counted over the vectors of that folder that the first rung's slice holds. Each run, in
//! either tier, is made on a thread of its own, and the floors are read and judged on threads of
//! their own meanwhile (`journeys/driver/apart.rs`), so the scoreboard takes about as long as its
//! slowest run. `SNAPSHOTS=overwrite` writes the scoreboard again from the runs, on purpose;
//! `verify` never does.

mod driver;

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::thread;

use kit::floor::{self, Floor, Floors};
use kit::journey::{Came, Under};
use kit::scoreboard::{self, Scoreboard};
use kit::{Answer, Driver, Refusal, Shown};

use driver::InProcess;
use driver::http;
use driver::paired::each_beside;
use driver::unread;

/// The floor's file of the kernel's driver, joined to the crate's folder so that `verify` sees
/// that these tests read it.
fn kernel_floor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/passed.txt")
}

/// The floor's file of the machine, joined as [`kernel_floor`] says.
fn machine_floor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/machine-passed.txt")
}

/// The folder of the conformance vectors, joined as [`kernel_floor`] says.
fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/vectors")
}

/// The folder of the scoreboard's two files.
fn snapshots() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/munus/snapshots")
}

/// The floors, as their files say: the names each holds, of the vectors in the folder; and the
/// first rung's part of the machine's, over the vectors of the folder in the first rung's slice.
/// The vectors are read and judged on as many threads as the machine runs at once, a share each,
/// and counted after (`floor::tally`).
fn floors() -> Floors {
    let vectors: Vec<(String, PathBuf)> = std::fs::read_dir(vectors())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter_map(|path| {
            let name = path
                .file_name()?
                .to_str()?
                .strip_suffix(".jsonl")?
                .to_owned();
            Some((name, path))
        })
        .collect();
    let of = vectors.len();
    let kernel = std::fs::read_to_string(kernel_floor()).unwrap();
    let machine = std::fs::read_to_string(machine_floor()).unwrap();
    let passed = floor::listed(&machine);
    let threads = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    let share = vectors.len().div_ceil(threads).max(1);
    let judged: Vec<(&str, Option<String>)> = thread::scope(|scope| {
        let judging: Vec<_> = (vectors.chunks(share))
            .map(|share| {
                scope.spawn(move || {
                    (share.iter())
                        .map(|(name, path)| {
                            let text = std::fs::read_to_string(path).unwrap();
                            (name.as_str(), floor::first_rung(&text).unwrap())
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (judging.into_iter())
            .flat_map(|judged| judged.join().unwrap())
            .collect()
    });
    let first_rung = floor::tally(judged, &passed);
    Floors {
        kernel: Floor {
            passed: floor::names(&kernel),
            of,
        },
        machine: Floor {
            passed: passed.len(),
            of,
        },
        first_rung: Some(first_rung),
    }
}

/// Each run that holds in process and breaks through a running munus, or breaks in process and
/// holds through it, and each pair of runs in the kit's order that are not of one journey under one
/// thing, in words; a run not built in either tier is no such difference, and the scoreboard writes its
/// step and the driver's words.
fn split(in_process: &[scoreboard::Run], through: &[scoreboard::Run]) -> Vec<String> {
    let broke = |came: &Came| matches!(came, Came::Broke { .. });
    (in_process.iter().zip(through))
        .filter(|(inside, over)| {
            (inside.journey.word, inside.under) != (over.journey.word, over.under)
                || (inside.came == Came::Held && broke(&over.came))
                || (broke(&inside.came) && over.came == Came::Held)
        })
        .map(|(inside, over)| {
            format!(
                "{} under {}: in process {:?}; {} under {}: through a running munus {:?}",
                inside.journey.word,
                inside.under.word(),
                inside.came,
                over.journey.word,
                over.under.word(),
                over.came
            )
        })
        .collect()
}

/// The journey of an expiry to an absent sender holds in process, with no fault and under each
/// fault armed at the courier's write.
///
/// Scenario: through the machine over the embedded store in memory, `ana` and `bo` register,
/// `ana` sends `bo` a message that may stay open 300 seconds, and nobody comes; the courier
/// passes a second before the deadline; the clock moves past it and the courier passes, then
/// passes again. The run is made three times: with no fault; with the answer to the first pass
/// after the deadline lost after its write landed; and with that write failed before it landed.
///
/// Expected behavior:
/// - each of the three runs holds: before the deadline, and after the pass a second before it,
///   `ana` is served no ending; after the first pass past it she is served `expired` once where
///   its write landed and nothing where it failed; after the next pass she is served `expired`
///   exactly once, and the ended task no longer reads as one that waits.
#[test]
fn the_expiry_journey_holds_in_process_with_no_fault_and_under_each_fault() {
    let runs = came("holds", "expiry-to-an-absent-sender");

    assert_eq!(
        runs,
        [
            Under::Nothing,
            Under::Fault(kit::Fault::LoseTheNextAnswer),
            Under::Fault(kit::Fault::FailTheNextCommit),
        ]
        .map(|under| (under, Came::Held))
    );
}

/// What each run of the journey named `word` came to in process, under each thing it runs
/// under, through a fresh driver whose store is named for `test`.
fn came(test: &str, word: &str) -> Vec<(Under, Came)> {
    let journey = kit::journey::JOURNEYS
        .iter()
        .find(|journey| journey.word == word)
        .unwrap();
    journey
        .under
        .iter()
        .map(|under| {
            let name = format!("{test}-{word}-{}", under.word());
            (*under, (journey.run)(&mut InProcess::named(&name), *under))
        })
        .collect()
}

/// The two journeys of a retry under an id hold in process: through the same machine, and
/// through a second machine over the same store.
///
/// Scenario: through the machine over the embedded store in memory, `ana` sends `bo` a message
/// under the id `ana-1` and sends it again under that id, twice. Through the same machine the
/// run is made with no fault, with the send's answer lost after its write landed, and with that
/// write failed before it landed; it then sends the id with other content, and a new message
/// under `ana-2`. Through a second machine, started over the same store and anchor after the
/// send's answer was lost or its write failed, the run is made under each fault, after a send
/// from `bo` to `ana` that lands first, and ends with the new message under `ana-2` and a read
/// of `ana`'s address.
///
/// Expected behavior:
/// - each run holds: one task waits at `bo` after the send where its write landed, and none
///   where it failed; each retry is answered with one task, the same each time, where the send
///   named it, the same, and it is a task that waits; one task waits at `bo` after the retries;
///   through the same machine, the id with other content is refused `id_conflict`; after the new
///   message, two wait; and through a second machine, `bo`'s earlier task still waits at `ana`.
#[test]
fn the_retry_journeys_hold_in_process_through_one_machine_and_through_a_second() {
    let lost = came("retry", "retry-after-a-lost-answer");
    let restarted = came("retry", "retry-after-a-restart");

    assert_eq!(
        lost,
        [
            Under::Nothing,
            Under::Fault(kit::Fault::LoseTheNextAnswer),
            Under::Fault(kit::Fault::FailTheNextCommit),
        ]
        .map(|under| (under, Came::Held))
    );
    assert_eq!(
        restarted,
        [
            Under::Fault(kit::Fault::LoseTheNextAnswer),
            Under::Fault(kit::Fault::FailTheNextCommit),
        ]
        .map(|under| (under, Came::Held))
    );
}

/// The echo loop is cut off in process by the limit for a pair, which each side's refusal names.
///
/// Scenario: through the machine over the embedded store in memory, at the default lines,
/// `ana` and `bo` each send the other a new message in turn, a minute apart, and go on past
/// the twentieth.
///
/// Expected behavior:
/// - the run holds: the first twenty messages land, and the twenty-first, `ana`'s, and the
///   twenty-second, `bo`'s, are each refused by `limit for a pair`.
#[test]
fn the_echo_loop_is_cut_off_in_process_by_the_limit_for_a_pair() {
    assert_eq!(
        came("echo", "an-echo-loop-cut-off"),
        [(Under::Nothing, Came::Held)]
    );
}

/// The journey of a question shown and answered holds in process, with no fault and under each
/// fault armed at the pull's keep and again at the answer's commit.
///
/// Scenario: through the machine over the embedded store in memory, `ana` and `bo` register,
/// `ana` sends `bo` a question that may stay open fifteen minutes, `bo` takes the task and pulls
/// it into the turn `work`, `ana` reads her endings, and `bo` answers under the id `bo-1`. Under
/// each fault, the fault is armed for the pull's keep, and the pull is made again; then armed for
/// the answer's commit, `ana` reads her endings, and the answer is made again under its id.
///
/// Expected behavior:
/// - each of the three runs holds: the turn shows the task alone, once, with what `ana` asked,
///   after the pull or the pull made again; `ana` is served no ending while it is shown; between
///   the faulted answer and its retry she is served the ending completed by the answer where the
///   write landed, and nothing where it failed; and after the answer she is served that ending,
///   once.
#[test]
fn the_question_journey_holds_in_process_with_no_fault_and_under_each_fault() {
    assert_eq!(
        came("question", "a-question-shown-and-answered"),
        [
            Under::Nothing,
            Under::Fault(kit::Fault::LoseTheNextAnswer),
            Under::Fault(kit::Fault::FailTheNextCommit),
        ]
        .map(|under| (under, Came::Held))
    );
}

/// A pull before the take is refused `not_held` in process, and the same pull after the take shows
/// the task: the question journey's take is what lets its pull show it.
///
/// Scenario: through the machine over the embedded store in memory, `ana` and `bo` register and
/// `ana` sends `bo` a question that may stay open fifteen minutes; `bo`'s runtime pulls the task
/// into the turn `work` before taking it, then takes it and pulls it again (§4.6).
///
/// Expected behavior:
/// - the pull before the take is refused `not_held`, naming no rule;
/// - the take is done;
/// - the pull after the take is answered with a turn that shows the task alone, once, with what
///   `ana` asked.
#[test]
fn a_pull_before_the_take_is_refused_not_held_in_process() {
    let mut driver = InProcess::named("not-held");
    let (_, bo, task) = kit::journey::sent(&mut driver, "which branch?", 900).unwrap();
    let fetch = core::slice::from_ref(&task);

    let before = driver.pull(&bo, "work", fetch);
    let taken = driver.take(&bo, &task);
    let after = driver.pull(&bo, "work", fetch);

    let not_held = Refusal {
        code: "not_held".to_owned(),
        rule: None,
    };
    assert_eq!(before, Answer::Refused(not_held));
    assert_eq!(taken, Answer::Done(()));
    assert_eq!(
        after,
        Answer::Done(vec![Shown::saying(&task, "which branch?")])
    );
}

/// The journey of a tell attended holds in process: an attend completes the tell only once a
/// cursor has shown it.
///
/// Scenario: through the machine over the embedded store in memory, `ana` tells `bo` that the
/// build is green; `bo` takes the task, pulls it into the turn `first` and attends it with no
/// cursor; pulls into `first` again; pulls it into the turn `second`, reports the cursor shown
/// through it, and attends `second`; `ana` reads her endings after each turn and after the
/// cursor.
///
/// Expected behavior:
/// - the run holds: each turn shows the task alone, once, with what `ana` said; after `first` is
///   attended, and after the cursor, `ana` is served nothing; the pull into `first` once it has
///   ended is refused `turn_ended`; after `second` is attended she is served the ending completed
///   by attention, once.
#[test]
fn the_tell_journey_holds_in_process_once_a_cursor_has_shown_the_task() {
    assert_eq!(
        came("tell", "a-tell-attended"),
        [(Under::Nothing, Came::Held)]
    );
}

/// The journey of a task taken and never shown holds in process: it expires at its deadline.
///
/// Scenario: through the machine over the embedded store in memory, `ana` sends `bo` a task that
/// may stay open fifteen minutes; `bo` takes it and never pulls it; the courier passes a second
/// before the deadline, and again past it.
///
/// Expected behavior:
/// - the run holds: one task waits at `bo` before the take and after it; `ana` is served nothing
///   after the take and after the pass before the deadline; after the pass past it she is served
///   `expired`, once, and nothing waits at `bo`.
#[test]
fn the_taken_journey_holds_in_process_and_the_task_expires_at_its_deadline() {
    assert_eq!(
        came("taken", "taken-never-shown"),
        [(Under::Nothing, Came::Held)]
    );
}

/// The journey of a session taken over holds in process, with no fault and under each fault armed
/// at the second session's pull.
///
/// Scenario: through the machine over the embedded store in memory, `ana` tells `bo` three things;
/// `bo`'s session takes the three tasks, pulls them into the turn `work`, reports the cursor shown
/// through the last, and makes no more calls. A second session of `bo` registers at the same seat,
/// a new start of its registration (§3.3), reads its seat, pulls the first and the last into its
/// own turn `work`, and attends with no cursor of its own; `ana` reads her endings.
/// Under each fault, the fault is armed for the second session's pull, and the pull is made again.
///
/// Expected behavior:
/// - each of the three runs holds: the first session's turn shows the three, each once, with what
///   `ana` said; all three wait at `bo` when the second session starts; its turn shows the first
///   and the last alone, each once, with what `ana` said, after the pull or the pull made again;
///   after the attend `ana` is served the ending of each of those two completed by attention,
///   once, and the middle one alone still waits at `bo`.
#[test]
fn the_takeover_journey_holds_in_process_with_no_fault_and_under_each_fault() {
    assert_eq!(
        came("takeover", "a-session-taken-over"),
        [
            Under::Nothing,
            Under::Fault(kit::Fault::LoseTheNextAnswer),
            Under::Fault(kit::Fault::FailTheNextCommit),
        ]
        .map(|under| (under, Came::Held))
    );
}

/// The journey of a task set aside holds in process, with no fault and under each fault armed at
/// the fourth session's pull.
///
/// Scenario: through the machine over the embedded store in memory, `ana` tells `bo` one thing,
/// and `bo`'s runtime takes it. Two of `bo`'s sessions in a row pull it into the turn `work` and
/// make no more calls, each followed at his seat by a new start of his registration (§3.3), which
/// ends the turn before it unfinished. `ana` tells `bo` a second thing; a third session takes it,
/// pulls both, and makes no more calls. A fourth session pulls both into `work`; then names both
/// again in a pull of that turn, as a runtime does that was never told it lost one; then, as the
/// refusal's fix says, pulls each alone. It reports the cursor shown through the second and
/// attends. `ana` reads her endings, her head and whether the first waits; `bo` reads his head; the
/// owner's seat is read from the store. Under each fault, the fault is armed for the fourth
/// session's pull; where its write failed, the pull is made again.
///
/// Expected behavior:
/// - each of the three runs holds: each session that dies is shown what it pulled, each once, with
///   what `ana` said; the fourth session's pull, or that pull made again, shows the second alone,
///   the first being set aside at its line of showings (§4.5); the pull that names both again, and
///   the pull of the first alone, are refused `not_held`; the pull of the second alone shows it;
///   after the attend `ana` is served the second's ending, completed by attention, once, and no
///   ending of the first; `ana` and the owner's seat are each served one `aside` of the first, and
///   `bo` none; and the first still waits.
#[test]
fn the_aside_journey_holds_in_process_with_no_fault_and_under_each_fault() {
    assert_eq!(
        came("aside", "a-task-set-aside"),
        [
            Under::Nothing,
            Under::Fault(kit::Fault::LoseTheNextAnswer),
            Under::Fault(kit::Fault::FailTheNextCommit),
        ]
        .map(|under| (under, Came::Held))
    );
}

/// The kit's scoreboard, in both forms, is what its two files hold.
///
/// Scenario: every journey run in process through the paired driver, each run on a thread of its
/// own, which makes each call in two spaces, through the wire's words and as the kernel's, and
/// answers the journey from the wire's.
/// After each call it compares the two answers as the kit reads them: an act done or refused, with
/// its code and rule; the tasks a pull shows, each with its message's author, kind and text; the
/// position a cursor leaves; the endings served, the words that a task was set aside, the tasks
/// that wait and whether a task waits. It compares the two ledgers too, entry by entry with the
/// content kept beside each. Meanwhile every journey run through a running munus: the built
/// program started for each run on the held clock, its store in a directory of the run's own where
/// the journey starts it again and in memory where it does not, and called over HTTP through the
/// client, each run on a thread of its own, all joined before the test goes on or fails. Each
/// cursor's kept position and each act's outcome, which the kit does not read, are kept in both
/// tiers. Meanwhile too, the floors are read from `spec/passed.txt`, `spec/machine-passed.txt` and
/// `spec/vectors`, the vectors judged on threads of their own, and the first rung's part of the
/// machine's counted over the vectors in its slice. The paired runs and the runs through a running
/// munus are folded with the floors into the scoreboard; `SNAPSHOTS` not set to `overwrite`.
///
/// Expected behavior:
/// - the paired driver finds no difference, in an answer as the kit reads it or in a ledger;
/// - each run through a running munus that holds has the same kept positions and outcomes, call
///   by call, as in process, and each that does not the same up to its stop;
/// - no run breaks, in either tier: each runs the program's own code, so a run that breaks is a
///   fault to mend, and never a score to write;
/// - no run holds in process and breaks through a running munus, or breaks in process and holds
///   through it;
/// - every run not built through a running munus stops at a step the kit declares, for the reason
///   it declares, in `scoreboard::DECLARED`;
/// - `snapshots/kit.line.txt` holds the line a person reads, byte for byte;
/// - `snapshots/kit.line.json` holds the JSON an agent reads, byte for byte.
#[test]
fn the_kit_s_line_is_what_its_two_files_hold() {
    let ((floors, (runs, found)), through) = http::beside(|| each_beside("line", floors));
    let differences = found.differences;
    let unread = unread::differ(&found.unread, &through, |run| {
        format!("line-{}-{}", run.journey.word, run.under.word())
    });
    let through: Vec<scoreboard::Run> = through.into_iter().map(|(run, _)| run).collect();
    assert_eq!(
        differences,
        Vec::<String>::new(),
        "The wire and in process differ, so the scoreboard is not written."
    );
    assert_eq!(
        unread,
        Vec::<String>::new(),
        "A cursor's kept position or an act's outcome differs between the tiers, so the scoreboard is not written."
    );
    let broke: Vec<String> = (runs.iter().chain(&through))
        .filter(|run| matches!(run.came, Came::Broke { .. }))
        .map(|run| {
            let tier = run.tier.word();
            format!(
                "{} under {}, {tier}: {:?}",
                run.journey.word,
                run.under.word(),
                run.came
            )
        })
        .collect();
    assert_eq!(
        broke,
        Vec::<String>::new(),
        "A run broke, which is a fault of the program to mend and never a score to write, so the scoreboard is not written."
    );
    let split = split(&runs, &through);
    assert!(
        split.is_empty(),
        "A run holds in one tier and breaks in the other, so the scoreboard is not written: {split:#?}"
    );
    let board = Scoreboard {
        runs: [runs, through].concat(),
        floors,
    };
    let undeclared: Vec<String> = (board.undeclared().iter())
        .map(|run| {
            format!(
                "{} under {}: {:?}",
                run.journey.word,
                run.under.word(),
                run.came
            )
        })
        .collect();
    assert!(
        undeclared.is_empty(),
        "A run through a running munus is not built at a step the kit does not declare, so the scoreboard is not written: {undeclared:#?}"
    );
    let forms = [
        ("kit.line.txt", board.text()),
        ("kit.line.json", board.json().unwrap()),
    ];
    let overwrite = std::env::var("SNAPSHOTS").is_ok_and(|value| value == "overwrite");

    let mut differ = Vec::new();
    for (file, written) in forms {
        let path = snapshots().join(file);
        if overwrite {
            std::fs::write(&path, &written).unwrap();
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(written.as_str()) {
            differ.push(format!("{file}, which the runs now write as:\n{written}"));
        }
    }
    assert!(
        differ.is_empty(),
        "The kit's scoreboard differs from its files: {differ:#?}. Read the change, then run `SNAPSHOTS=overwrite cargo nextest run -p munus journeys` to write them again."
    );
}
