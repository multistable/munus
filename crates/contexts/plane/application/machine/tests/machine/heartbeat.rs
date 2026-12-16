// SPDX-License-Identifier: Apache-2.0
//! The heartbeat through the machine (§1.3, §3.2, §5): a runtime that heartbeats keeps its
//! registration past its silence; one whose heartbeats stop is lapsed by the courier's pass at its
//! last heartbeat and its silence, and what is sent to its seat then waits there; a heartbeat whose
//! keep failed or whose answer was lost, made again, is one renewal; two heartbeats at once never
//! move a registration's time back; a heartbeat by another principal renews nothing; and one
//! decided before a step that moved its registration moves no due time; and one a release before
//! this one kept still holds its registration (`older`). None takes a revision. Each journey's test
//! names the invariants it holds, in the kit's words.

mod older;

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::admit::beat::Beat;
use kernel::project::{Seen, Thing};
use kernel::seats::beat::Heartbeat;
use kernel::shape::ask::Heard;
use kernel::shape::ledger::{Bookmark, Fact, Id, Outcome, Signal, Signalled, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Breaks, Hold, Lease};
use kernel::shape::task::Task;
use munus_machine::{Admission, Failed, Pass, spell};
use store::{Beside, By, Courier, Error, Keep, Ledger};
use store_suite::Point as Lost;

use crate::moving::Point;
use crate::showing::landed;
use crate::space::{
    World, agent, answered, declare, lines, made, principal, register, send, space, take,
};

/// The silence of the lease of `agent`, in seconds, as an agent's registration states it by
/// default (§3.2).
const SILENCE: u64 = 90;

/// The owner's declaration of `agent`, each hold of which lapses after [`SILENCE`] seconds that
/// work under it or a heartbeat that names it breaks (§3.2).
fn leased() -> Stated {
    let mut stated = declare();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut stated {
        declaration.lease = Some(Lease {
            silence: Time(SILENCE),
            breaks: Breaks::Work,
        });
    }
    stated
}

/// A space where the owner declared `agent` as [`leased`] and each of `who` registered, in that
/// order, at 0; and each one's registration.
pub fn registered(name: &str, who: &[&str]) -> (World, Vec<Id>) {
    let mut world = World::new(name, lines());
    landed(world.act("owner", None, leased()));
    let registrations = (who.iter())
        .map(|who| {
            let verdict = landed(world.act(who, None, register(who)));
            match verdict.receipt.map(|receipt| receipt.refers) {
                Some(Referred::One(hold)) => hold,
                other => panic!("the take made no hold: {other:?}"),
            }
        })
        .collect();
    (world, registrations)
}

/// `who`'s heartbeat naming `hold`, through the machine, at the time the clock is set to.
pub fn beat(world: &World, who: &str, hold: &Id) -> Result<Heard, Failed> {
    let heartbeat = Heartbeat {
        credential: Credential(who.to_owned()),
        hold: hold.clone(),
    };
    answered(world.machine.signal::<Beat>(&principal(who), &heartbeat))
}

/// What a heartbeat heard kept: the hold it names, when it came and when the hold next falls due;
/// none where the plane kept nothing. A failure names what it came to.
pub fn kept(came: Result<Heard, Failed>) -> Option<(Id, u64, Option<u64>)> {
    let heard = came.unwrap_or_else(|failed| panic!("the heartbeat failed: {failed:?}"));
    assert!(heard.due.is_empty() && heard.facts.is_empty() && heard.heads.is_empty());
    match heard.kept {
        Ok(Some(Signalled::Heartbeat { hold, kept })) => {
            Some((hold, kept.at.0, kept.due.map(|due| due.0)))
        }
        Ok(None) => None,
        other => panic!("the heartbeat kept something else: {other:?}"),
    }
}

/// Each item of the store's due list in every space, as its fact's id and its due time.
fn due(world: &World) -> Vec<(String, u64)> {
    let items = answered(world.machine.store().due(Time(1_000_000), None, 100));
    (items.unwrap().into_iter())
        .map(|item| (item.about.0, item.at.0))
        .collect()
}

/// When the last heartbeat naming `hold` came, as the store keeps it beside the ledger.
fn last_beat(world: &World, hold: &Id) -> Option<u64> {
    let kept = answered(
        world
            .machine
            .store()
            .signal(&space(), Signal::Heartbeat, hold),
    );
    kept.unwrap().map(|kept| kept.at.0)
}

/// The hold `id` as the store holds it.
fn hold(world: &World, id: &Id) -> Hold {
    let read = answered(
        world
            .machine
            .store()
            .read(&space(), By::Facts(vec![id.clone()])),
    );
    match (read.unwrap().rows.first()).map(|row| spell::read_fact(&row.written)) {
        Some(Ok(Fact::Hold(hold))) => hold,
        other => panic!("no hold `{}`: {other:?}", id.0),
    }
}

/// Each entry of what a pass landed, as its id, its word and what it applied; a pass that did not
/// land names what it came to.
fn ends(came: Result<Pass, Failed>) -> Vec<(String, String, Outcome)> {
    let Ok(Pass::Landed { reacted, .. }) = came else {
        panic!("the pass did not land: {came:?}");
    };
    (reacted.due.iter())
        .map(|entry| {
            let word = (entry.declared.said.first()).map(|said| format!("{said:?}"));
            (entry.id.0.clone(), word.unwrap_or_default(), entry.outcome)
        })
        .collect()
}

/// Whether the task `id` waits with the plane at its seat, as its sender `ana` reads it.
fn waits(world: &World, id: &str) -> bool {
    let read = world.read("ana", agent("ana"), Thing::Task(Id(id.to_owned())));
    matches!(
        read,
        Ok(Seen::Task {
            task: Task::Waiting(_),
            ..
        })
    )
}

/// The word of a hold's end lapsed by its lease, as a pass's entry states it.
fn lapsed() -> String {
    r#"Name(Name("lapsed"))"#.to_owned()
}

/// What `due` applied, as an entry of the plane's states it.
const fn at(due: u64) -> Outcome {
    Outcome::Applied { due: Time(due) }
}

/// A runtime that heartbeats keeps its registration past its silence: each heartbeat moves its
/// due time to the silence after it, and takes no revision.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: the owner declares `agent` with a lease of 90 seconds that work or a heartbeat
/// breaks; `bo` registers at 0, then heartbeats at 60 and at 120, naming his registration; the
/// courier passes at 100 and at 200, each past 90 seconds from the take (§1.3, §3.2; §8.2,
/// step 1).
///
/// Expected behavior:
/// - each heartbeat is kept: when it came, the registration next due 90 seconds after it, at 150
///   and then at 210;
/// - neither pass finds anything due: each is quiet;
/// - the registration is live, and the due list holds it at 210, its one item;
/// - the ledger reads as it did after the take.
#[test]
fn a_runtime_that_heartbeats_keeps_its_registration_past_its_silence() {
    let (world, registrations) = registered("beating", &["bo"]);
    let bo = &registrations[0];
    let before = world.ledger();

    world.at(60);
    let first = kept(beat(&world, "bo", bo));
    world.at(100);
    let early = world.react();
    world.at(120);
    let second = kept(beat(&world, "bo", bo));
    world.at(200);
    let late = world.react();

    assert_eq!(first, Some((bo.clone(), 60, Some(150))));
    assert_eq!(second, Some((bo.clone(), 120, Some(210))));
    assert_eq!((early, late), (Ok(Pass::Quiet), Ok(Pass::Quiet)));
    assert!(matches!(hold(&world, bo), Hold::Live(_)));
    assert_eq!(due(&world), [(bo.0.clone(), 210)]);
    assert_eq!(world.ledger(), before);
}

/// A runtime whose heartbeats stop is lapsed by the courier's pass at its last heartbeat and its
/// silence, and returns what it had in hand to its seat; what is sent to the seat then waits
/// there, and nothing is accepted under the registration that ended.
///
/// Holds `ended-holds-are-powerless` and `nothing-lost`.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0, and `ana`
/// sends `status?` to `agent/bo`; `bo` takes it at 30 and heartbeats at 60, then stops; `ana`
/// heartbeats at 60 and 120. The courier passes at 149 and at 160. Then `ana` sends `and this?` to
/// `agent/bo`; `bo` takes it as `agent/bo`, and heartbeats naming his registration; then registers
/// again, a new start, and takes both tasks (§3.2, §3.3 rules 3 and 5, §5, §8.4).
///
/// Expected behavior:
/// - the pass at 149 is quiet;
/// - the pass at 160 lands the plane's one `end` of `bo`'s registration, lapsed, due at 150, and
///   the registration has ended then; `ana`'s stays in the due list at 210;
/// - `status?`'s task is with the plane again, waiting at `agent/bo`, as `ana` reads it;
/// - `ana`'s second send lands, its task waiting at `agent/bo`;
/// - `bo`'s take of it is refused `not_holder`, and his heartbeat keeps nothing; neither takes a
///   revision;
/// - his new registration and his takes of both tasks land.
#[test]
fn a_runtime_whose_heartbeats_stop_is_lapsed_at_its_last_heartbeat_and_its_silence() {
    let (mut world, registrations) = registered("heartbeats stopped", &["bo", "ana"]);
    let (bo, ana) = (&registrations[0], &registrations[1]);
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));
    world.at(30);
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    world.at(60);
    kept(beat(&world, "bo", bo));
    kept(beat(&world, "ana", ana));
    world.at(120);
    kept(beat(&world, "ana", ana));

    world.at(149);
    let early = world.react();
    world.at(160);
    let lapse = ends(world.react());
    let (ended, listed) = (hold(&world, bo), due(&world));
    let returned = waits(&world, "task-1");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    let sent = waits(&world, "task-2");
    let before = world.ledger();
    let refused = world.act("bo", Some(agent("bo")), take("task-2"));
    let late = kept(beat(&world, "bo", bo));
    let after = world.ledger();
    landed(world.act("bo", None, register("bo")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));

    assert_eq!(early, Ok(Pass::Quiet));
    assert_eq!(lapse, [(format!("end:{}:1", bo.0), lapsed(), at(150))]);
    assert!(matches!(ended, Hold::Ended(ended) if ended.ended == Time(150)));
    assert_eq!(listed, [(ana.0.clone(), 210)]);
    assert_eq!((returned, sent), (true, true));
    let code = match refused {
        Ok(Admission::Refused {
            verdict, at: None, ..
        }) => verdict.act.err().map(|r| r.code.0),
        other => panic!("the take was not refused alone: {other:?}"),
    };
    assert_eq!((code, late), (Some("not_holder".to_owned()), None));
    assert_eq!(after, before);
}

/// A heartbeat whose keep failed, or whose answer was lost, made again is one renewal: its
/// registration falls due a silence after the last heartbeat kept, and no revision is taken.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence and `bo` registers at 0; at 60 `bo`
/// heartbeats with the store's answer to the keep lost after the keep, and again at once; at 70
/// with the keep failing before the store sees it, and again at 75. The courier passes at 164 and
/// at 165 (§1.3, §3.2; §9, clause 7).
///
/// Expected behavior:
/// - each faulted heartbeat is answered unsure, with the store's `Unavailable`;
/// - each made again is kept: at 60, due at 150; at 75, due at 165;
/// - the last kept is the one at 75, and the due list holds the registration at 165, its one item;
/// - the ledger reads as it did after the take;
/// - the pass at 164 is quiet, and the one at 165 lands the registration's end, lapsed, due at 165.
#[test]
fn a_heartbeat_whose_keep_failed_or_whose_answer_was_lost_is_one_renewal_made_again() {
    let (world, registrations) = registered("beaten again", &["bo"]);
    let bo = &registrations[0];
    let before = world.ledger();
    let faults = world.machine.store().inner();

    world.at(60);
    faults.arm(Lost::BeforeTheAnswer);
    let lost = beat(&world, "bo", bo);
    let again = kept(beat(&world, "bo", bo));
    world.at(70);
    faults.arm(Lost::BeforeTheCommit);
    let failed = beat(&world, "bo", bo);
    world.at(75);
    let once_more = kept(beat(&world, "bo", bo));
    let (newest, listed, after) = (last_beat(&world, bo), due(&world), world.ledger());
    world.at(164);
    let early = world.react();
    world.at(165);
    let lapse = ends(world.react());

    let unsure = Err(Failed::Unsure(Error::Unavailable));
    assert_eq!((lost, failed), (unsure.clone(), unsure));
    assert_eq!(again, Some((bo.clone(), 60, Some(150))));
    assert_eq!(once_more, Some((bo.clone(), 75, Some(165))));
    assert_eq!((newest, listed), (Some(75), vec![(bo.0.clone(), 165)]));
    assert_eq!(after, before);
    assert_eq!(early, Ok(Pass::Quiet));
    assert_eq!(lapse, [(format!("end:{}:1", bo.0), lapsed(), at(165))]);
}

/// A heartbeat by a principal that does not hold the registration it names renews nothing, and
/// the registration lapses at the silence after its own last renewal.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0; at 60
/// `ana` heartbeats naming `bo`'s registration, and then her own; the courier passes at 90 (§3.1,
/// §3.2).
///
/// Expected behavior:
/// - `ana`'s heartbeat naming `bo`'s registration keeps nothing, and her own is kept, due at 150;
/// - the pass lands the plane's one `end` of `bo`'s registration, lapsed, due at 90;
/// - the due list holds `ana`'s registration at 150, its one item.
#[test]
fn a_heartbeat_by_another_principal_renews_nothing() {
    let (world, registrations) = registered("another's", &["bo", "ana"]);
    let (bo, ana) = (&registrations[0], &registrations[1]);

    world.at(60);
    let stranger = kept(beat(&world, "ana", bo));
    let own = kept(beat(&world, "ana", ana));
    world.at(90);
    let lapse = ends(world.react());

    assert_eq!((stranger, own), (None, Some((ana.clone(), 60, Some(150)))));
    assert_eq!(lapse, [(format!("end:{}:1", bo.0), lapsed(), at(90))]);
    assert_eq!(due(&world), [(ana.0.clone(), 150)]);
}

/// A heartbeat decided before a step that moved its registration is decided again, at the store's
/// time: it never rests on the registration as it stood before the step.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0, and `ana`
/// sends `status?` to `agent/bo`; at 60 `bo` heartbeats, and between its conversation and its keep
/// the clock moves to 70 and `bo` takes the task through another machine on the same store, work
/// under his registration (§3.2; §8.1, step 4).
///
/// Expected behavior:
/// - the take lands at 70;
/// - the heartbeat, decided again, is kept at 70, due at 160;
/// - the last heartbeat kept is the one at 70, and the due list holds `bo`'s registration at 160
///   and `ana`'s at 90.
#[test]
fn a_heartbeat_decided_before_a_step_that_moved_its_registration_is_decided_again() {
    let (mut world, registrations) = registered("a heartbeat overtaken", &["bo", "ana"]);
    let (bo, ana) = (&registrations[0], &registrations[1]);
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));
    let (another, hand) = (world.another(), world.hand());
    world.machine.store().arm(Point::Keep, move || {
        hand(70);
        let taking = made("bo", Some(agent("bo")), "act-bo", take("task-1"));
        let came = answered(another.admit(&principal("bo"), &taking, b"content"));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    });

    world.at(60);
    let heard = kept(beat(&world, "bo", bo));

    assert_eq!(heard, Some((bo.clone(), 70, Some(160))));
    assert_eq!(last_beat(&world, bo), Some(70));
    let mut listed = due(&world);
    listed.sort();
    let mut expected = vec![(bo.0.clone(), 160), (ana.0.clone(), 90)];
    expected.sort();
    assert_eq!(listed, expected);
}

/// Two heartbeats at once never move a registration's time back: one kept over a heartbeat kept
/// since it was decided is decided again, at the store's time, and keeps the later.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence and `bo` registers at 0; at 60 `bo`
/// heartbeats, and between its conversation and its keep the clock moves to 70 and another
/// replica of `bo`'s runtime heartbeats through another machine on the same store, naming the same
/// registration (§1.3, §3.3: replicas share one registration).
///
/// Expected behavior:
/// - the heartbeat decided at 60 is decided again and kept at 70, the registration due at 160;
/// - the last heartbeat kept is the one at 70, and the due list holds the registration at 160,
///   its one item;
/// - the ledger reads as it did after the take.
#[test]
fn two_heartbeats_at_once_never_move_a_registration_s_time_back() {
    let (world, registrations) = registered("at once", &["bo"]);
    let bo = registrations[0].clone();
    let before = world.ledger();
    let (another, hand, theirs) = (world.another(), world.hand(), bo.clone());
    world.machine.store().arm(Point::Keep, move || {
        hand(70);
        let heartbeat = Heartbeat {
            credential: Credential("bo".to_owned()),
            hold: theirs,
        };
        let came = answered(another.signal::<Beat>(&principal("bo"), &heartbeat));
        assert!(came.is_ok(), "{came:?}");
    });

    world.at(60);
    let heard = kept(beat(&world, "bo", &bo));

    assert_eq!(heard, Some((bo.clone(), 70, Some(160))));
    assert_eq!(last_beat(&world, &bo), Some(70));
    assert_eq!(due(&world), [(bo.0.clone(), 160)]);
    assert_eq!(world.ledger(), before);
}

/// A heartbeat found behind one kept since it was decided is decided again, and keeps the later:
/// it never moves a registration's time back, though the heartbeat it read is the one standing.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence and `bo` registers at 0; at 60 `bo`
/// heartbeats, and between its conversation and its read of the heartbeat kept, the clock moves
/// one second on, to 61, and another replica of `bo`'s runtime heartbeats through another machine on the same
/// store (§1.3, §3.3).
///
/// Expected behavior:
/// - the heartbeat decided at 60 is decided again and kept at 61, the registration due at 151;
/// - the last heartbeat kept is the one at 61, and the due list holds the registration at 151,
///   its one item.
#[test]
fn a_heartbeat_found_behind_one_kept_since_is_decided_again() {
    let (world, registrations) = registered("behind", &["bo"]);
    let bo = registrations[0].clone();
    let (another, hand, theirs) = (world.another(), world.hand(), bo.clone());
    world.machine.store().arm(Point::Signal, move || {
        hand(61);
        let heartbeat = Heartbeat {
            credential: Credential("bo".to_owned()),
            hold: theirs,
        };
        let came = answered(another.signal::<Beat>(&principal("bo"), &heartbeat));
        assert!(came.is_ok(), "{came:?}");
    });

    world.at(60);
    let heard = kept(beat(&world, "bo", &bo));

    assert_eq!(heard, Some((bo.clone(), 61, Some(151))));
    assert_eq!(last_beat(&world, &bo), Some(61));
    assert_eq!(due(&world), [(bo.0.clone(), 151)]);
}

/// A heartbeat whose registration a courier's pass lapsed between its decision and its keep is
/// decided again, and keeps nothing: it is never answered as kept beside a registration that has
/// ended, as the reference model gives it with the pass first.
///
/// Holds `ended-holds-are-powerless`.
///
/// Scenario: `agent` lapses after 90 seconds of silence and `bo` registers at 0; at 89 `bo`
/// heartbeats, and between its conversation and its keep the clock moves to 95 and the courier
/// passes through another machine on the same store, landing the registration's end, lapsed, due
/// at 90 (§1.3, §3.2; §8.2, step 1).
///
/// Expected behavior:
/// - the pass lands;
/// - the heartbeat, decided again, keeps nothing;
/// - the registration has ended at 90, no heartbeat is kept about it, and nothing is due.
#[test]
fn a_heartbeat_overtaken_by_its_registration_s_lapse_keeps_nothing() {
    let (world, registrations) = registered("lapsed first", &["bo"]);
    let bo = registrations[0].clone();
    let (another, hand) = (world.another(), world.hand());
    world.machine.store().arm(Point::Keep, move || {
        hand(95);
        let came = answered(another.react());
        assert!(matches!(came, Ok(Pass::Landed { .. })), "{came:?}");
    });

    world.at(89);
    let heard = kept(beat(&world, "bo", &bo));

    assert_eq!(heard, None);
    assert!(matches!(hold(&world, &bo), Hold::Ended(ended) if ended.ended == Time(90)));
    assert_eq!((last_beat(&world, &bo), due(&world)), (None, Vec::new()));
}

/// A heartbeat whose registration a courier's pass lapsed between its decision and its read of
/// the heartbeat standing is decided again, and keeps nothing.
///
/// Holds `ended-holds-are-powerless`.
///
/// Scenario: `agent` lapses after 90 seconds of silence and `bo` registers at 0; at 95, with no
/// pass yet, `bo` heartbeats, and between its conversation and its read of the heartbeat standing
/// the courier passes through another machine on the same store, landing the registration's end,
/// lapsed, due at 90 (§1.3, §3.2; §8.2, step 1).
///
/// Expected behavior:
/// - the pass lands;
/// - the heartbeat, decided again, keeps nothing;
/// - the registration has ended at 90, and no heartbeat is kept about it.
#[test]
fn a_heartbeat_whose_registration_lapses_before_it_reads_the_one_kept_keeps_nothing() {
    let (world, registrations) = registered("lapsed between", &["bo"]);
    let bo = registrations[0].clone();
    let another = world.another();
    world.machine.store().arm(Point::Signal, move || {
        let came = answered(another.react());
        assert!(matches!(came, Ok(Pass::Landed { .. })), "{came:?}");
    });

    world.at(95);
    let heard = kept(beat(&world, "bo", &bo));

    assert_eq!(heard, None);
    assert!(matches!(hold(&world, &bo), Hold::Ended(ended) if ended.ended == Time(90)));
    assert_eq!(last_beat(&world, &bo), None);
}

/// What keeps, through another handle on the same store, the heartbeat of `bo` naming `hold` as
/// the machine keeps one decided at 89 at the head `decided`: due at 179, over none kept.
fn late_beat(world: &World, hold: &Id, decided: Bookmark) -> impl FnOnce() + Send + 'static {
    let (another, hold) = (world.another(), hold.clone());
    move || {
        let kept = store::Kept {
            at: Time(89),
            value: spell::beat(Time(89)),
            due: Some(Time(89 + SILENCE)),
        };
        let came = answered(another.store().keep_over(
            &space(),
            (Signal::Heartbeat, &hold),
            kept,
            decided,
            None,
        ));
        assert_eq!(came, Ok(Keep::Kept));
    }
}

/// The bookmark of the last entry of the space's ledger.
fn head(world: &World) -> Bookmark {
    let last = world.ledger().pop().unwrap();
    Bookmark {
        generation: last.generation,
        revision: last.revision,
    }
}

/// A courier's pass rests on the heartbeat it read: one kept between its reads and its commit
/// sends it back to decide again, and the registration it would have lapsed stays.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence and `bo` registers at 0; at 95 the courier
/// passes, its reads finding `bo`'s registration due at 90 and no heartbeat; between its reads and
/// its commit, a heartbeat of `bo`'s decided at 89 is kept on the same store, as one made before
/// the pass began whose keep came late (§1.3, §3.2; §8.2, step 1).
///
/// Expected behavior:
/// - the pass, decided again, is quiet;
/// - the registration is live, the last heartbeat kept is the one at 89, and the due list holds the
///   registration at 179, its one item;
/// - the ledger reads as it did after the take.
#[test]
fn a_pass_raced_by_a_heartbeat_is_decided_again_and_lapses_nothing() {
    let (world, registrations) = registered("raced pass", &["bo"]);
    let bo = &registrations[0];
    let before = world.ledger();
    world
        .machine
        .store()
        .arm(Point::Commit, late_beat(&world, bo, head(&world)));

    world.at(95);
    let pass = world.react();

    assert_eq!(pass, Ok(Pass::Quiet));
    assert!(matches!(hold(&world, bo), Hold::Live(_)));
    assert_eq!(last_beat(&world, bo), Some(89));
    assert_eq!(due(&world), [(bo.0.clone(), 179)]);
    assert_eq!(world.ledger(), before);
}

/// An act rests on the heartbeat its step read: one kept between its reads and its commit sends it
/// back to decide again, and its author's registration, which it would have found lapsed, stays.
///
/// Holds `ended-holds-are-powerless`, which holds only of a hold that has ended.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0, and `ana`
/// sends `status?` to `agent/bo`, then heartbeats at 60; at 95 `bo` takes the task, its reads
/// finding his registration due at 90 and no heartbeat; between its reads and its commit, a
/// heartbeat of `bo`'s decided at 89 is kept on the same store (§3.2; §8.1, step 4).
///
/// Expected behavior:
/// - the take, decided again, lands, and records no end of `bo`'s registration;
/// - the last heartbeat kept is the one at 89.
#[test]
fn an_act_raced_by_its_author_s_heartbeat_is_decided_again_and_lands() {
    let (mut world, registrations) = registered("raced act", &["bo", "ana"]);
    let (bo, ana) = (&registrations[0], &registrations[1]);
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));
    world.at(60);
    kept(beat(&world, "ana", ana));
    world
        .machine
        .store()
        .arm(Point::Commit, late_beat(&world, bo, head(&world)));

    world.at(95);
    let verdict = landed(world.act("bo", Some(agent("bo")), take("task-1")));

    assert!(verdict.due.is_empty(), "{:?}", verdict.due);
    assert_eq!(last_beat(&world, bo), Some(89));
}

/// A courier's pass rests on a heartbeat it read as kept: one kept over it between the pass's reads
/// and its commit sends it back to decide again.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` registers at 0 and heartbeats at 60;
/// at 155 the courier passes, its reads finding the registration due at 150 and the heartbeat at
/// 60; between its reads and its commit, a heartbeat of `bo`'s decided at 149 is kept over the one
/// at 60 on the same store (§1.3, §3.2; §8.2, step 1).
///
/// Expected behavior:
/// - the pass, decided again, is quiet;
/// - the registration is live, and the due list holds it at 239, its one item.
#[test]
fn a_pass_that_read_a_heartbeat_kept_rests_on_it() {
    let (world, registrations) = registered("rests on one kept", &["bo"]);
    let bo = registrations[0].clone();
    world.at(60);
    kept(beat(&world, "bo", &bo));
    let (another, theirs, decided) = (world.another(), bo.clone(), head(&world));
    world.machine.store().arm(Point::Commit, move || {
        let kept = store::Kept {
            at: Time(149),
            value: spell::beat(Time(149)),
            due: Some(Time(149 + SILENCE)),
        };
        let came = answered(another.store().keep_over(
            &space(),
            (Signal::Heartbeat, &theirs),
            kept,
            decided,
            Some(&spell::beat(Time(60))),
        ));
        assert_eq!(came, Ok(Keep::Kept));
    });

    world.at(155);
    let pass = world.react();

    assert_eq!(pass, Ok(Pass::Quiet));
    assert!(matches!(hold(&world, &bo), Hold::Live(_)));
    assert_eq!(due(&world), [(bo.0.clone(), 239)]);
}
