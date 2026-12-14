// SPDX-License-Identifier: Apache-2.0
//! A loop kept running, polled with no runtime: a run that ends is a failure, told and started
//! again after a pause that doubles; a failure as an event of the log says it, a store that
//! cannot be used by its cause and its database's own code; and what a pass held is said a line
//! for each reaction not built.

use std::cell::RefCell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Waker};
use std::time::Duration;

use cli::serve::{Failed as Said, Failure};
use kernel::shape::hand::{Carries, Outstanding};
use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space, Time};
use kernel::shape::seats::{Door, Seat};
use machine::Failed;

use super::{Made, holds, kept, refusal, refused, said, unsent};

/// The door of the registration `r1` at `http://door.example/bell`, which rings a bell.
fn door() -> Door {
    Door {
        registration: Id("r1".to_owned()),
        address: Name("http://door.example/bell".to_owned()),
        carries: Carries::Bell,
        wait: Time(30),
        at_once: 1,
    }
}

/// The key `agent/run/k0` in the space `dev`.
fn key() -> Seat {
    Seat {
        space: Space(Name("dev".to_owned())),
        role: Name("agent".to_owned()),
        point: Name("run/k0".to_owned()),
    }
}

/// The bell of the hand `h1` of `t1` at [`key`], first rung at [`door`].
fn bell() -> Outstanding {
    Outstanding {
        id: Id("h1".to_owned()),
        at: Bookmark {
            generation: Generation(1),
            revision: Revision(4),
        },
        task: Id("t1".to_owned()),
        key: key(),
        door: door(),
        attempt: 1,
        carries: Carries::Bell,
        counts_until: Time(30),
    }
}

/// A loop that fails is started again after each failure, and each failure is told, the pause
/// before each start doubling to at most five seconds.
///
/// Scenario: a loop whose first eight runs each end at once with a fault naming its number, and
/// whose ninth holds; each pause ends at once. The kept loop is polled once.
///
/// Expected behavior:
/// - it is still running;
/// - the loop was started nine times;
/// - the eight faults were told, in order;
/// - the pauses were 0.1, 0.2, 0.4, 0.8, 1.6, 3.2, 5 and 5 seconds.
#[test]
fn a_loop_that_fails_is_started_again_after_a_pause_that_doubles() {
    let (started, told, paused) = (
        RefCell::new(0_u32),
        RefCell::new(Vec::new()),
        RefCell::new(Vec::new()),
    );
    let run = || {
        let number = {
            let mut started = started.borrow_mut();
            *started += 1;
            *started
        };
        async move {
            if number <= 8 {
                Failed::Fault(format!("run {number}"))
            } else {
                std::future::pending().await
            }
        }
    };
    let pause = |after: Duration| {
        paused.borrow_mut().push(after);
        std::future::ready(())
    };

    let mut keeping = pin!(kept(run, |failed| told.borrow_mut().push(failed), pause));
    let polled = keeping
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()));

    assert!(polled.is_pending());
    assert_eq!(*started.borrow(), 9);
    let faults: Vec<Failed> = (1..=8)
        .map(|number| Failed::Fault(format!("run {number}")))
        .collect();
    assert_eq!(*told.borrow(), faults);
    let millis: Vec<u128> = paused.borrow().iter().map(Duration::as_millis).collect();
    assert_eq!(millis, [100, 200, 400, 800, 1_600, 3_200, 5_000, 5_000]);
}

/// Each failure is said with its kind and its own words, in the space it failed in.
///
/// Scenario: a failure of each kind the machine gives in the space `dev`: not built, a fault, the
/// store's error `unavailable`, and a commit's answer lost.
///
/// Expected behavior:
/// - each is said in `dev`, asserted whole: `not_built` and `fault` with the machine's words,
///   `store` and `unsure` with the store's.
#[test]
fn each_failure_is_said_with_its_kind_and_its_own_words() {
    let failures = [
        Failed::NotBuilt("a capacity".to_owned()),
        Failed::Fault("a held value did not read back".to_owned()),
        Failed::Store(store::Error::Unavailable),
        Failed::Unsure(store::Error::Unavailable),
    ];

    let saids: Vec<Said> = failures.iter().map(|failed| said("dev", failed)).collect();

    let unavailable = store::Error::Unavailable.to_string();
    let expected = [
        (Failure::NotBuilt, "a capacity".to_owned()),
        (Failure::Fault, "a held value did not read back".to_owned()),
        (Failure::Store, unavailable.clone()),
        (Failure::Unsure, unavailable),
    ]
    .map(|(kind, note)| Said {
        space: "dev".to_owned(),
        kind,
        note,
        repeated: 0,
    });
    assert_eq!(saids, expected);
}

/// A store that cannot be used is said as the store's failure, its note naming the cause and the
/// database's own code.
///
/// Scenario: in the space `dev`, three failures of a store that cannot be used: SQLite's volume
/// full (`SQLITE_FULL`), Postgres refusing a role (`42501`), and the file system's read-only volume
/// under the anchor.
///
/// Expected behavior:
/// - each is said in `dev` as `store`, its note the store's words, the cause and the code, asserted
///   whole.
#[test]
fn a_store_that_cannot_be_used_is_said_with_its_cause_and_its_code() {
    let causes = [
        store::Cause::Full(store::Code::Sqlite("SQLITE_FULL")),
        store::Cause::Unopenable(store::Code::Sqlstate(*b"42501")),
        store::Cause::ReadOnly(store::Code::System(std::io::ErrorKind::ReadOnlyFilesystem)),
    ];

    let notes: Vec<Said> = (causes.iter())
        .map(|cause| said("dev", &Failed::Store(store::Error::Unusable(*cause))))
        .collect();

    let expected = [
        "the store cannot be used as it stands: the volume that holds it, or this user's quota on \
         it, is full (SQLITE_FULL)",
        "the store cannot be used as it stands: it cannot be opened or changed as this user, or is \
         gone (SQLSTATE 42501)",
        "the store cannot be used as it stands: its files, or its server, take no writes (the \
         system's `ReadOnlyFilesystem`)",
    ]
    .map(|note| Said {
        space: "dev".to_owned(),
        kind: Failure::Store,
        note: note.to_owned(),
        repeated: 0,
    });
    assert_eq!(notes, expected);
}

/// A bell refused before it left is said as `bell.refused`, naming the door and why, never the
/// token; a bell the door did not answer, or answered, is said as nothing.
///
/// Scenario: the bell of the hand `h1` at the door of the registration `r1` at
/// `http://door.example/bell`, refused for the token's file, refused for the door's address, timed
/// out, and garbled.
///
/// Expected behavior:
/// - the two refusals are said in the space `dev`, of the kind `refused`, each note naming `r1`,
///   the URL and why;
/// - the other two are said as nothing.
#[test]
fn a_bell_refused_before_it_left_is_said_naming_the_door_and_why() {
    use door_http::Unrung;
    use machine::{Rung, Unreplied};

    let bell = bell();
    let unreplied = |why: Unrung| Rung::Unreplied(Unreplied::Door(why));

    let said = [
        unreplied(Unrung::Credential(
            "the token's file `/run/token` cannot be read".to_owned(),
        )),
        unreplied(Unrung::Refused(
            "the door's address 10.0.0.1 is not public".to_owned(),
        )),
        unreplied(Unrung::TimedOut),
        Rung::Unreplied(Unreplied::Garbled),
    ]
    .map(|rung| refused("dev", &bell, &rung));

    let note = |why: &str| {
        Some(Said {
            space: "dev".to_owned(),
            kind: Failure::Refused,
            note: format!("the door of the registration `r1` at `http://door.example/bell`: {why}"),
            repeated: 0,
        })
    };
    assert_eq!(
        said,
        [
            note("the token's file `/run/token` cannot be read"),
            note("the door's address 10.0.0.1 is not public"),
            None,
            None,
        ]
    );
}

/// A wake's call refused before it left is told as `wake.refused`, naming the door and why, never
/// the token, where a bell is told as `bell.refused`: a call is named as a call.
///
/// Scenario: the call of the wake owed to `t1`, attempt 1, at the door of the registration `r1`
/// at `http://door.example/bell`, refused for the door's address; and what the log tells of a
/// bell refused so (§8.4, rule 7).
///
/// Expected behavior:
/// - the call's refusal is said in `dev`, of the kind `refused`, naming `r1`, the URL and why;
/// - it is told as `wake.refused`, and a bell refused so as `bell.refused`.
#[test]
fn a_wake_s_call_refused_before_it_left_is_told_as_wake_refused() {
    use door_http::Unrung;
    use kernel::shape::hand::Call;
    use machine::Unreplied;

    let call = Call {
        id: Id("c1".to_owned()),
        task: Id("t1".to_owned()),
        key: key(),
        door: door(),
        attempt: 1,
        counts_until: Time(30),
    };
    let why = "the door's address 10.0.0.1 is not public";

    let said = unsent(
        "dev",
        &door(),
        &Unreplied::Door(Unrung::Refused(why.to_owned())),
    );

    let expected = Said {
        space: "dev".to_owned(),
        kind: Failure::Refused,
        note: format!("the door of the registration `r1` at `http://door.example/bell`: {why}"),
        repeated: 0,
    };
    assert_eq!(said, Some(expected.clone()));
    assert_eq!(
        refusal(&Made::Call(call))(expected.clone()).name(),
        "wake.refused"
    );
    assert_eq!(
        refusal(&Made::Bell(bell()))(expected).name(),
        "bell.refused"
    );
}

/// What a pass held is said as `courier.held`, a line for each reaction not built that it met, in
/// the order it first met each, naming the first fact held there, how many more, and the kernel's
/// words, which name the step; a pass that held nothing is said as nothing.
///
/// Scenario: a pass in `dev` that held `t1` at a pool, `h1` at the end of its source, and `t2`
/// and `t3` at a pool; a quiet pass.
///
/// Expected behavior:
/// - the first is said as two lines, both of the kind `not_built` in `dev`: `t1` and 2 more at
///   the pool's words, then `h1` alone at the source's;
/// - the quiet pass is said as nothing.
#[test]
fn what_a_pass_held_is_said_a_line_for_each_reaction_not_built() {
    use kernel::shape::ask::Held;
    use kernel::shape::ledger::Id;
    use machine::Pass;

    let pool = "a task whose seat several live doors serve, a pool (§8.4, rule 2)";
    let source = "the end of a hold at the end of its source (§5; §8.2, step 1)";
    let held = |fact: &str, words: &'static str| Held {
        fact: Id(fact.to_owned()),
        words,
    };
    let pass = Pass::Held(vec![
        held("t1", pool),
        held("h1", source),
        held("t2", pool),
        held("t3", pool),
    ]);

    let said = holds("dev", &pass);
    let quiet = holds("dev", &Pass::Quiet);

    let line = |note: String| Said {
        space: "dev".to_owned(),
        kind: Failure::NotBuilt,
        note,
        repeated: 0,
    };
    assert_eq!(
        said,
        [
            line(format!(
                "the pass held `t1` and 2 more at what is not built, left due, and went on: {pool}"
            )),
            line(format!(
                "the pass held `h1` at what is not built, left due, and went on: {source}"
            )),
        ]
    );
    assert_eq!(quiet, []);
}
