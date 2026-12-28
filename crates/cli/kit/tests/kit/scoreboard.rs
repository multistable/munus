// SPDX-License-Identifier: Apache-2.0
//! The scoreboard's two forms, from runs made by hand: what was not counted says so; a held run
//! shows its journey's invariants in its tier; a broken run breaks them; a run not built counts
//! none; and an invariant that counts only in part has its part beside its name.

use munus_kit::Fault;
use munus_kit::floor::{Floor, Floors, Slice};
use munus_kit::invariant::Invariant;
use munus_kit::journey::{Came, JOURNEYS, Journey, Under};
use munus_kit::scoreboard::{DECLARED, Declared, Run, Scoreboard, Tier};
use serde_json::{Value, json};

/// Floors of 7 and 5 of 10 vectors, with the first rung's part not counted.
const FLOORS: Floors = Floors {
    kernel: Floor { passed: 7, of: 10 },
    machine: Floor { passed: 5, of: 10 },
    first_rung: None,
};

/// The first rung's invariants that the expiry journey does not hold, in the list's order.
const OTHERS: [&str; 10] = [
    "one-act-per-id",
    "shown-before-done",
    "canceled-stays-canceled",
    "loops-are-cut-off",
    "wakes-within-budget",
    "explained-on-one-read",
    "ended-holds-are-powerless",
    "addresses-stay-with-their-holder",
    "tells-are-free",
    "tampering-is-found",
];

/// A run of the expiry journey through `tier`, under `under`, that came to `came`.
fn run(tier: Tier, under: Under, came: Came) -> Run {
    Run {
        journey: &JOURNEYS[0],
        tier,
        under,
        came,
    }
}

/// The scoreboard of `runs`, with [`FLOORS`].
fn board(runs: Vec<Run>) -> Scoreboard {
    Scoreboard {
        runs,
        floors: FLOORS,
    }
}

/// With no run, every count but the floors is written `not yet counted`, never as a zero.
///
/// Scenario: a scoreboard of no run, with floors of 7 and 5 of 10 vectors.
///
/// Expected behavior:
/// - the line says how many journeys are written, that each tier is not yet counted, and that
///   the first rung's twelve invariants are broken by none and not yet counted, all twelve;
/// - the JSON says the same: each tier and each tier's shown invariants `not yet counted`, no
///   run, no invariant broken, twelve not yet counted, and the floors as given.
#[test]
fn with_no_run_what_was_not_counted_is_written_so_and_never_as_zero() {
    let board = board(Vec::new());
    let json: Value = serde_json::from_str(&board.json().unwrap()).unwrap();

    assert_eq!(
        board.text(),
        format!(
            "munus kit · journeys written {} · in process: not yet counted · through a running munus: not yet counted · the first rung's invariants 12: broke 0, not yet counted 12 · machine floor 5 of 10 vectors, its first-rung part not yet counted · kernel floor 7 of 10 vectors\n",
            JOURNEYS.len()
        )
    );
    assert_eq!(json["in_process"], json!("not yet counted"));
    assert_eq!(json["through_a_running_munus"], json!("not yet counted"));
    assert_eq!(json["runs"], json!([]));
    assert_eq!(json["first_rung"]["broke"], json!([]));
    assert_eq!(
        json["first_rung"]["shown_in_process"],
        json!("not yet counted")
    );
    assert_eq!(
        json["first_rung"]["not_yet_counted"]
            .as_array()
            .map(Vec::len),
        Some(12)
    );
    assert_eq!(
        json["machine_floor"],
        json!({"passed": 5, "of": 10, "first_rung": "not yet counted"})
    );
    assert_eq!(json["kernel_floor"], json!({"passed": 7, "of": 10}));
}

/// Runs that held in process show their journey's invariants in process, and the JSON keeps its
/// order.
///
/// Scenario: three runs of the expiry journey in process, under nothing, the answer lost and
/// the write failed, each held.
///
/// Expected behavior:
/// - the line counts three runs held in process, the other tier not yet counted, and shows
///   `nothing-lost`, with its part beside it, and `endings-reach-the-sender` in process, the
///   other ten not yet counted;
/// - the JSON holds its keys in the line's order, each run with its journey, tier, condition
///   and what it came to, and the same invariants, by their names alone;
/// - the JSON gives the part of each of the three invariants that count only in part, once, those
///   not yet counted among them.
#[test]
fn held_runs_show_their_journey_s_invariants_in_their_tier() {
    let runs = [
        Under::Nothing,
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ]
    .map(|under| run(Tier::InProcess, under, Came::Held));
    let board = board(runs.to_vec());
    let json: Value = serde_json::from_str(&board.json().unwrap()).unwrap();

    assert_eq!(
        board.text(),
        format!(
            "munus kit · journeys written {} · in process: runs 3, held 3, broke 0, not built 0 · through a running munus: not yet counted · the first rung's invariants 12: broke 0, shown in process 2 (nothing-lost (in part: until a restore, whose brief to each author is not built), endings-reach-the-sender), not yet counted 10 · machine floor 5 of 10 vectors, its first-rung part not yet counted · kernel floor 7 of 10 vectors\n",
            JOURNEYS.len()
        )
    );
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "journeys_written",
            "in_process",
            "through_a_running_munus",
            "runs",
            "first_rung",
            "machine_floor",
            "kernel_floor"
        ]
    );
    assert_eq!(
        json["runs"][1],
        json!({"journey": "expiry-to-an-absent-sender", "tier": "in process", "under": "lose-the-next-answer", "came": "held"})
    );
    assert_eq!(
        json["first_rung"],
        json!({
            "invariants": 12,
            "in_part": {
                "nothing-lost": "until a restore, whose brief to each author is not built",
                "ended-holds-are-powerless": "inside the ledger",
                "tampering-is-found": "by the hash chain",
            },
            "broke": [],
            "shown_in_process": ["nothing-lost", "endings-reach-the-sender"],
            "shown_through_a_running_munus": "not yet counted",
            "not_yet_counted": OTHERS,
        })
    );
}

/// A run that broke breaks every invariant its journey holds, whatever else held, and its step
/// and what came are written.
///
/// Scenario: two runs of the expiry journey in process: one held, one broke at the read after
/// the pass.
///
/// Expected behavior:
/// - the line counts one held and one broken, and the two invariants as broken, none shown;
/// - the broken run's JSON carries its step and what came.
#[test]
fn a_broken_run_breaks_its_journey_s_invariants_and_writes_its_step() {
    let broke = Came::Broke {
        step: "read after the pass",
        what: "the sender was served [] where [Expired] was due".to_owned(),
    };
    let board = board(vec![
        run(Tier::InProcess, Under::Nothing, Came::Held),
        run(
            Tier::InProcess,
            Under::Fault(Fault::FailTheNextCommit),
            broke,
        ),
    ]);
    let json: Value = serde_json::from_str(&board.json().unwrap()).unwrap();

    assert!(
        board.text().contains(" · in process: runs 2, held 1, broke 1, not built 0 · ")
            && board.text().contains(": broke 2 (nothing-lost (in part: until a restore, whose brief to each author is not built), endings-reach-the-sender), shown in process 0, not yet counted 10 · "),
        "{}",
        board.text()
    );
    assert_eq!(
        json["runs"][1],
        json!({
            "journey": "expiry-to-an-absent-sender",
            "tier": "in process",
            "under": "fail-the-next-commit",
            "came": "broke",
            "step": "read after the pass",
            "what": "the sender was served [] where [Expired] was due",
        })
    );
}

/// A run not built counts in its tier and shows no invariant.
///
/// Scenario: one run of the expiry journey in process, not built at the courier's pass.
///
/// Expected behavior:
/// - the line counts one run not built in process, and all twelve invariants not yet counted.
#[test]
fn a_run_not_built_counts_in_its_tier_and_shows_no_invariant() {
    let board = board(vec![run(
        Tier::InProcess,
        Under::Nothing,
        Came::NotBuilt {
            step: "the courier's pass",
            what: "the courier".to_owned(),
        },
    )]);

    assert!(
        board
            .text()
            .contains(" · in process: runs 1, held 0, broke 0, not built 1 · ")
            && board
                .text()
                .contains(": broke 0, shown in process 0, not yet counted 12 · "),
        "{}",
        board.text()
    );
}

/// A run through a running munus is counted in that tier and shows its invariants there.
///
/// Scenario: one held run of the expiry journey through a running munus, and none in process.
///
/// Expected behavior:
/// - the line says in process is not yet counted, counts the run through a running munus, and
///   shows the two invariants there;
/// - the JSON's invariants shown in process are not yet counted, and those shown through a
///   running munus are the two.
#[test]
fn a_run_through_a_running_munus_is_counted_and_shows_its_invariants_there() {
    let board = board(vec![run(
        Tier::ThroughARunningMunus,
        Under::Nothing,
        Came::Held,
    )]);
    let json: Value = serde_json::from_str(&board.json().unwrap()).unwrap();

    assert!(
        board.text().contains(" · in process: not yet counted · through a running munus: runs 1, held 1, broke 0, not built 0 · ")
            && board.text().contains(": broke 0, shown through a running munus 2 (nothing-lost (in part: until a restore, whose brief to each author is not built), endings-reach-the-sender), not yet counted 10 · "),
        "{}",
        board.text()
    );
    assert_eq!(
        json["first_rung"]["shown_in_process"],
        json!("not yet counted")
    );
    assert_eq!(
        json["first_rung"]["shown_through_a_running_munus"],
        json!(["nothing-lost", "endings-reach-the-sender"])
    );
}

/// A journey made by hand, which holds `ended-holds-are-powerless` alone: none written does.
static ENDED_HOLDS: Journey = Journey {
    word: "a-journey-made-by-hand",
    says: "Nothing happens in it.",
    holds: &[Invariant::EndedHoldsArePowerless],
    under: &[Under::Nothing],
    restarts: false,
    run: |_, _| Came::Held,
};

/// The line writes the part of an invariant that counts only in part beside its name, whether it
/// was shown or broken.
///
/// Scenario: a journey made by hand that holds `ended-holds-are-powerless` alone, run once in
/// process: on one board it held, on the other it broke.
///
/// Expected behavior:
/// - the first board's line shows it in process, `(in part: inside the ledger)` beside its name;
/// - the second's counts it as broken, the same beside its name.
#[test]
fn an_invariant_in_part_is_written_with_its_part_where_it_is_shown_and_where_it_broke() {
    let line = |came: Came| {
        board(vec![Run {
            journey: &ENDED_HOLDS,
            ..run(Tier::InProcess, Under::Nothing, came)
        }])
        .text()
    };

    let shown = line(Came::Held);
    let broke = line(Came::Broke {
        step: "the act",
        what: "it was admitted".to_owned(),
    });

    assert!(
        shown.contains(": broke 0, shown in process 1 (ended-holds-are-powerless (in part: inside the ledger)), not yet counted 11 · "),
        "{shown}"
    );
    assert!(
        broke.contains(": broke 1 (ended-holds-are-powerless (in part: inside the ledger)), shown in process 0, not yet counted 11 · "),
        "{broke}"
    );
}

/// The first rung's part of the machine's floor, where it was counted, is written by vector and
/// by scenario in both forms.
///
/// Scenario: a scoreboard of no run, with floors of 7 and 5 of 10 vectors, and the first rung's
/// part of the machine's counted: 3 of 4 vectors, and 2 of 3 scenarios.
///
/// Expected behavior:
/// - the line says the machine floor is 5 of 10 vectors, in the first rung's slice 3 of 4
///   vectors and 2 of 3 scenarios;
/// - the JSON's machine floor holds the same, the slice's vectors and scenarios each as passed
///   and of.
#[test]
fn the_first_rung_s_part_of_the_machine_floor_is_written_by_vector_and_by_scenario() {
    let board = Scoreboard {
        runs: Vec::new(),
        floors: Floors {
            first_rung: Some(Slice {
                vectors: Floor { passed: 3, of: 4 },
                scenarios: Floor { passed: 2, of: 3 },
            }),
            ..FLOORS
        },
    };
    let json: Value = serde_json::from_str(&board.json().unwrap()).unwrap();

    assert!(
        board.text().contains(
            " · machine floor 5 of 10 vectors, in the first rung's slice 3 of 4 vectors and 2 of 3 scenarios · "
        ),
        "{}",
        board.text()
    );
    assert_eq!(
        json["machine_floor"],
        json!({
            "passed": 5,
            "of": 10,
            "first_rung": {
                "vectors": {"passed": 3, "of": 4},
                "scenarios": {"passed": 2, "of": 3},
            },
        })
    );
}

/// The step of `a-task-set-aside` that reads what the owner was told, which a running munus serves.
const OWNERS_READ: &str = "read what the owner was told";

/// A run through a running munus may come to not built only at a step the kit declares for its
/// journey, for the reason it declares, and the scoreboard lists every other.
///
/// Scenario: runs made by hand. Through a running munus: one not built at each declared step, in
/// the journey it is declared for, saying its declared reason; one of the same journey and step
/// saying another reason, as a driver that dropped the fault would; one of the echo loop not built
/// at `the courier's pass under the fault`, a step declared for another journey; one of the retry
/// through a restart not built at `restart`, which no declaration names; and two of the task set
/// aside, not built at `the fourth session's cursor`, a step of its own that none names, and at
/// `read what the owner was told`, which none names now that a running munus serves the owner's
/// read. Of the tell attended: one in process not built at `the cursor`, and through a running
/// munus one that held and one that broke there.
///
/// Expected behavior:
/// - each declared step names a journey that is written, and gives a reason;
/// - each run not built at a declared step for its reason is read as that step, and none of them
///   is listed;
/// - the run saying another reason, the echo loop's, the restart's and the task set aside's two
///   are listed, in that order, and no other: neither the run in process nor those that held or
///   broke. The second of the task set aside's is the owner's read, which a running munus serves,
///   so a run not built there is no want of reach.
#[test]
fn a_run_through_a_running_munus_may_come_to_not_built_only_at_a_declared_step() {
    let journey = |word: &str| {
        JOURNEYS
            .iter()
            .find(|journey| journey.word == word)
            .unwrap()
    };
    let through = |word: &str, step: &'static str, what: &str| Run {
        journey: journey(word),
        tier: Tier::ThroughARunningMunus,
        under: Under::Nothing,
        came: Came::NotBuilt {
            step,
            what: what.to_owned(),
        },
    };
    let declared: Vec<Run> = DECLARED
        .iter()
        .map(|step| through(step.journey(), step.step(), step.why()))
        .collect();
    let courier = DECLARED[0];
    let cursor = through("a-tell-attended", "the cursor", "a stop");
    let others = vec![
        through(courier.journey(), courier.step(), "another reason"),
        through("an-echo-loop-cut-off", courier.step(), courier.why()),
        through("retry-after-a-restart", "restart", "a stop"),
        Run {
            tier: Tier::InProcess,
            ..cursor.clone()
        },
        Run {
            came: Came::Held,
            ..cursor.clone()
        },
        Run {
            came: Came::Broke {
                step: "the cursor",
                what: "a refusal".to_owned(),
            },
            ..cursor
        },
        through("a-task-set-aside", "the fourth session's cursor", "a stop"),
        through("a-task-set-aside", OWNERS_READ, "the server answered 501"),
    ];

    let read: Vec<Option<Declared>> = declared.iter().map(Declared::of).collect();
    let board = board([declared, others].concat());
    let listed: Vec<(&str, String)> = (board.undeclared().iter())
        .map(|run| (run.journey.word, format!("{:?}", run.came)))
        .collect();

    for step in DECLARED {
        assert!(
            JOURNEYS
                .iter()
                .any(|journey| journey.word == step.journey())
        );
        assert_ne!(step.why(), "");
    }
    assert_eq!(read, DECLARED.map(Some));
    let not_built =
        |step: &str, what: &str| format!("NotBuilt {{ step: {step:?}, what: {what:?} }}");
    let set_aside = |step: &str, what: &str| ("a-task-set-aside", not_built(step, what));
    assert_eq!(
        listed,
        [
            (
                courier.journey(),
                not_built(courier.step(), "another reason")
            ),
            (
                "an-echo-loop-cut-off",
                not_built(courier.step(), courier.why())
            ),
            ("retry-after-a-restart", not_built("restart", "a stop")),
            set_aside("the fourth session's cursor", "a stop"),
            set_aside(OWNERS_READ, "the server answered 501"),
        ]
    );
}
