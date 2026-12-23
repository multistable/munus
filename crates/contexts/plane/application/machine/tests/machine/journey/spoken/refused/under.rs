// SPDX-License-Identifier: Apache-2.0
//! The hold a runtime says it makes an act `under` (§3.3, rule 3): an act of one that a newer start
//! at its seat replaced is refused `superseded`, and changes nothing; one that names a hold that is
//! no live registration of its author's there, `not_holder`; a retry is answered first, whatever
//! it says; a take's receipt says the incarnation it began, until a newer start replaces it; an
//! apply of a plan is judged by it as a send is; and the acts it is not read of stop as not built.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::shape::seats::Places;
use munus_machine::{Acted, Failed};
use wire::Refusal;

use super::super::spoken;
use crate::showing::landed;
use crate::space::{World, agent, declare_for, lines, register, send};

/// A space where the owner let `places` hold each seat of `agent`, and ana and bo each hold their
/// own, ana's `hold-1` and bo's `hold-2`.
fn fleet(name: &str, places: u32) -> World {
    let mut world = World::new(name, lines());
    let mut declared = declare_for(None);
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut declared {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(places),
        });
    }
    landed(world.act("owner", None, declared));
    for who in ["ana", "bo"] {
        landed(world.act(who, None, register(who)));
    }
    world
}

/// Ana's sends of `count` tasks to bo, `task-1` the first.
fn sent(world: &mut World, count: usize) {
    for nth in 1..=count {
        let text = format!("the task {nth}");
        landed(world.act("ana", Some(agent("ana")), send(agent("bo"), &text)));
    }
}

/// What bo is answered for the act `act` of `declared`, made as `agent/bo` under the id `id`, with
/// `more` fields after.
fn bo(world: &World, (id, act): (&str, &str), declared: &str, more: &str) -> Result<Acted, Failed> {
    let line = format!(
        r#"{{"id":"{id}","act":"{act}","as":{{"seat":"agent/bo"}},"declared":[{declared}]{more}}}"#
    );
    spoken(world, "bo", &line)
}

/// The field `under` naming `hold`, at `incarnation`.
fn under(hold: &str, incarnation: u64) -> String {
    format!(r#","under":{{"hold":"{hold}","incarnation":"{incarnation}"}}"#)
}

/// What an act refused as `refusal` is answered.
const fn refused(refusal: Refusal) -> Acted {
    Acted::Refused {
        refusal,
        rule: None,
    }
}

/// The incarnation that bo's take of his seat under the id `id`, stating `more` after it, is
/// answered with.
fn taken(world: &World, id: &str, more: &str) -> Option<u64> {
    match bo(world, (id, "take"), &format!(r#""agent/bo"{more}"#), "") {
        Ok(Acted::Receipt(receipt)) => receipt.incarnation.map(|at| at.get()),
        other => panic!("bo's take `{id}`: {other:?}"),
    }
}

/// Each act a runtime makes about its work is refused `superseded` once a newer start at its seat
/// replaced it, though its principal attends the seat, and changes nothing; and the newer one's
/// acts, the same ones, land.
///
/// Scenario: ana sent bo six tasks; bo's runtime takes five of them and sends ana one; then a newer
/// start of bo's takes the seat, its incarnation 2, and pulls `task-5` into the turn `turn-2`.
/// Each of the eight acts, the release of a hold beside that of a task, is made under bo's hold at
/// incarnation 1, then at 2.
///
/// Expected behavior:
/// - at 1, each is refused `superseded`, by no guard, and the ledger holds no more entries;
/// - at 2, each lands.
#[test]
fn every_act_of_a_replaced_runtime_is_refused_superseded_and_changes_nothing() {
    let mut world = fleet("under-superseded", 1);
    sent(&mut world, 6);
    for nth in 1..=5 {
        let task = format!(r#"["task","task-{nth}"]"#);
        assert!(bo(&world, (&format!("t{nth}"), "take"), &task, "").is_ok());
    }
    let asked = r#""agent/ana""#;
    assert!(bo(&world, ("s0", "send"), asked, r#","content":"and yours?""#).is_ok());
    assert_eq!(taken(&world, "n2", ""), Some(2));
    world
        .pull("bo", agent("bo"), "turn-2", &["task-5"])
        .unwrap();
    let acts = [
        (
            "send",
            r#""agent/ana",["turn","none"]"#,
            r#","content":"ready soon""#,
        ),
        ("take", r#"["task","task-6"]"#, ""),
        ("report", r#"["task","task-1"]"#, ""),
        ("answer", r#"["task","task-1"]"#, r#","content":"ready""#),
        ("refuse", r#"["reason","declined"],["task","task-2"]"#, ""),
        ("release", r#"["task","task-3"]"#, ""),
        ("cancel", r#"["task","task-7"]"#, ""),
        ("attend", r#""turn-2""#, ""),
        ("release", r#"["hold","hold-2"]"#, ""),
    ];
    let made = |at: u64| -> Vec<Result<Acted, Failed>> {
        (acts.iter().enumerate())
            .map(|(nth, (act, declared, content))| {
                let more = format!("{content}{}", under("hold-2", at));
                bo(&world, (&format!("at-{at}-{nth}"), act), declared, &more)
            })
            .collect()
    };

    let before = world.ledger().len();
    let former = made(1);
    let after = world.ledger().len();
    let newer = made(2);

    for (answer, act) in former.iter().zip(&acts) {
        assert_eq!(*answer, Ok(refused(Refusal::superseded())), "{act:?}");
    }
    assert_eq!(after, before);
    for (answer, act) in newer.iter().zip(&acts) {
        assert!(
            matches!(answer, Ok(Acted::Receipt(_))),
            "{act:?}: {answer:?}"
        );
    }
}

/// An act under a hold that is no live registration of its author's at the seat is refused
/// `not_holder`, though its author attends the seat by another at the same incarnation; and one
/// that names its hold alone is judged by the hold alone.
///
/// Scenario: ana sent bo two tasks; bo's runtime releases its hold, `hold-2`, and another start of
/// his takes the seat; bo takes `task-1` under `hold-2`, under `hold-1`, which is ana's, and under
/// `hold-9`, which is none, each at the incarnation the new hold is at; then `task-1` under the new
/// hold at that incarnation; and `task-2` under it with no incarnation.
///
/// Expected behavior:
/// - the first three are refused `not_holder`; the others land.
#[test]
fn an_act_under_a_hold_its_author_does_not_attend_by_is_refused_not_holder() {
    let mut world = fleet("under-another", 1);
    sent(&mut world, 2);
    assert!(bo(&world, ("r1", "release"), r#"["hold","hold-2"]"#, "").is_ok());
    let live = taken(&world, "n2", "").unwrap();
    let task = |id: &str, task: &str, more: &str| {
        bo(&world, (id, "take"), &format!(r#"["task","{task}"]"#), more)
    };

    let others =
        ["hold-2", "hold-1", "hold-9"].map(|hold| task(hold, "task-1", &under(hold, live)));
    let own = task("own", "task-1", &under("hold-3", live));
    let alone = task("alone", "task-2", r#","under":{"hold":"hold-3"}"#);

    assert_eq!(others, [(); 3].map(|()| Ok(refused(Refusal::not_holder()))));
    assert!(matches!(own, Ok(Acted::Receipt(_))), "{own:?}");
    assert!(matches!(alone, Ok(Acted::Receipt(_))), "{alone:?}");
}

/// A retry of an act is answered as its first attempt was, whatever it says it is made under and
/// though a newer start replaced its runtime since: it is looked up before it is judged (§8.1,
/// step 2), and its digest leaves the hold out.
///
/// Scenario: ana sent bo a task; bo takes it under his hold at incarnation 1; a newer start of his
/// takes the seat; the act is sent again, under the hold at 1, at 2, and saying no hold.
///
/// Expected behavior:
/// - each is answered the first receipt, and the ledger holds no more entries.
#[test]
fn a_retry_of_a_replaced_runtime_s_act_is_answered_as_it_was_recorded() {
    let mut world = fleet("under-retried", 1);
    sent(&mut world, 1);
    let take = |more: &str| bo(&world, ("t1", "take"), r#"["task","task-1"]"#, more);

    let first = take(&under("hold-2", 1));
    assert_eq!(taken(&world, "n2", ""), Some(2));
    let before = world.ledger().len();
    let again = [under("hold-2", 1), under("hold-2", 2), String::new()].map(|more| take(&more));

    assert!(matches!(first, Ok(Acted::Receipt(_))), "{first:?}");
    for answer in &again {
        assert_eq!(*answer, first);
    }
    assert_eq!(world.ledger().len(), before);
}

/// The receipt of a take of a seat says the incarnation its runtime holds it at; and a retry of it
/// says that while the hold is at it, and none once a newer start replaced the runtime, so that no
/// retry gives a replaced runtime the incarnation of the one that replaced it. A seat of several
/// places says no start's place in the ledger, so that a retry there says none.
///
/// Scenario: bo starts at his seat, whose role lets one hold it, and the take is sent again; a
/// replica joins presenting incarnation 2, and its take is sent again; bo starts again, and each
/// take is sent again. Then the same start and its retry where the role lets two.
///
/// Expected behavior:
/// - the start and its retry say 2, the replica and its retry 2, and the later start 3;
/// - then the first two's retries say none, and the later start's 3;
/// - where two may hold the seat, the start says 2 and its retry none.
#[test]
fn a_take_s_receipt_says_its_incarnation_until_a_newer_start_replaces_it() {
    let world = fleet("under-receipts", 1);
    let several = fleet("under-receipts-several", 2);
    let joined = || taken(&world, "j1", r#",["incarnation","2"]"#);

    let live = [
        taken(&world, "n2", ""),
        taken(&world, "n2", ""),
        joined(),
        joined(),
    ];
    let later = taken(&world, "n3", "");
    let since = [taken(&world, "n2", ""), joined(), taken(&world, "n3", "")];
    let of_several = [taken(&several, "n2", ""), taken(&several, "n2", "")];

    assert_eq!(live, [Some(2); 4]);
    assert_eq!(later, Some(3));
    assert_eq!(since, [None, None, Some(3)]);
    assert_eq!(of_several, [Some(2), None]);
}

/// The digest of the plan bo makes under the id `id`, of `text` to the list of `agent/ana` alone.
fn planned(world: &World, id: &str, text: &str) -> String {
    let content = format!(r#","content":"{text}""#);
    match bo(
        world,
        (id, "send"),
        r#"["agent/ana"],["plan",true]"#,
        &content,
    ) {
        Ok(Acted::Receipt(receipt)) => match receipt.plan {
            Some(plan) => plan.digest.as_str().to_owned(),
            None => panic!("bo's plan `{id}` is answered with no plan"),
        },
        other => panic!("bo's plan `{id}`: {other:?}"),
    }
}

/// The hold bo's take of his seat under the id `id` opens, and the incarnation it is at.
fn started(world: &World, id: &str) -> (String, u64) {
    match bo(world, (id, "take"), r#""agent/bo""#, "") {
        Ok(Acted::Receipt(receipt)) => match (&receipt.opened[..], receipt.incarnation) {
            ([hold], Some(at)) => (hold.fact.as_str().to_owned(), at.get()),
            other => panic!("bo's start `{id}` opens {other:?}"),
        },
        other => panic!("bo's start `{id}`: {other:?}"),
    }
}

/// An apply of a plan is judged by the hold it says it is made under, as a send is: under a hold
/// at another incarnation than it says it is refused `superseded`, under one that ended,
/// `not_holder`, each leaving the plan waiting; under its live hold, or saying none, it passes.
///
/// Scenario: bo plans `ready?` and `done?`, each to the list of `agent/ana` alone; he applies the
/// first saying no hold; a newer start of his takes the seat, its incarnation 2, and he applies the
/// second under his hold at 1; his runtime releases that hold, `hold-2`, and another start of his
/// takes the seat; he applies the second under `hold-2`, and then under the new hold, each at the
/// incarnation the new hold is at (§3.3, rule 3; §5).
///
/// Expected behavior:
/// - the first apply lands;
/// - the second is refused `superseded`, then `not_holder`, each by no guard, and then lands.
#[test]
fn an_apply_is_judged_by_the_hold_it_says_as_a_send_is() {
    let world = fleet("under-applied", 1);
    let first = planned(&world, "p1", "ready?");
    let second = planned(&world, "p2", "done?");
    let apply = |id: &str, digest: &str, more: &str| {
        bo(
            &world,
            (id, "apply"),
            &format!(r#"["plan","{digest}"]"#),
            more,
        )
    };

    let unsaid = apply("y1", &first, "");
    assert_eq!(taken(&world, "n2", ""), Some(2));
    let former = apply("y2", &second, &under("hold-2", 1));
    assert!(bo(&world, ("r1", "release"), r#"["hold","hold-2"]"#, "").is_ok());
    let (hold, at) = started(&world, "n3");
    let ended = apply("y3", &second, &under("hold-2", at));
    let live = apply("y4", &second, &under(&hold, at));

    assert!(matches!(unsaid, Ok(Acted::Receipt(_))), "{unsaid:?}");
    assert_eq!(former, Ok(refused(Refusal::superseded())));
    assert_eq!(ended, Ok(refused(Refusal::not_holder())));
    assert!(matches!(live, Ok(Acted::Receipt(_))), "{live:?}");
}

/// A redrive made as a seat is judged by the hold it says, as a runtime's acts are, before power.
///
/// Scenario: in the space above, ana sent bo `task-1`; a newer start of bo's takes his seat, its
/// incarnation 2; bo, who holds the task and did not declare its role, redrives it as `agent/bo`
/// under his hold at 1, then at 2 (§3.3, rule 3; §4.5; §12).
///
/// Expected behavior:
/// - under the hold at 1 it is refused `superseded`;
/// - under it at 2 it is refused `no_power`: the hold is read, and passes.
#[test]
fn a_redrive_is_judged_by_the_hold_it_says() {
    let mut world = fleet("under-redriven", 1);
    sent(&mut world, 1);
    assert_eq!(taken(&world, "n2", ""), Some(2));
    let redrive = |id: &str, at: u64| {
        bo(
            &world,
            (id, "assign"),
            r#"["task","task-1"]"#,
            &under("hold-2", at),
        )
    };

    let former = redrive("d1", 1);
    let live = redrive("d2", 2);

    assert_eq!(former, Ok(refused(Refusal::superseded())));
    assert_eq!(live, Ok(refused(Refusal::no_power())));
}

/// The hold an act is made under is read of no take of a seat, which presents its incarnation
/// itself, nor of an act made as no seat: each stops as not built, and writes nothing.
///
/// Scenario: in the space above, with one task of bo's: bo's take of his seat, and the owner's
/// `rule`, cancel and redrive, made as `owner`, each saying bo's hold at the incarnation it is at.
///
/// Expected behavior:
/// - each stops as not built, naming `under`, and the ledger holds no more entries.
#[test]
fn an_act_that_is_read_under_no_hold_stops_as_not_built() {
    let mut world = fleet("under-unread", 1);
    sent(&mut world, 1);
    let at = under("hold-2", 1);
    let before = world.ledger().len();
    let owner = |act: &str, declared: &str| {
        let line =
            format!(r#"{{"id":"o-{act}","act":"{act}","as":"owner","declared":[{declared}]{at}}}"#);
        spoken(&world, "owner", &line)
    };

    let answers = [
        bo(&world, ("u1", "take"), r#""agent/bo""#, &at),
        owner("rule", r#""agent",["eligible","any"],["scope","key"]"#),
        owner("cancel", r#"["task","task-1"]"#),
        owner("assign", r#"["task","task-1"]"#),
    ];

    for answer in &answers {
        assert!(
            matches!(answer, Err(Failed::NotBuilt(why)) if why.contains("`under`")),
            "{answer:?}"
        );
    }
    assert_eq!(world.ledger().len(), before);
}
