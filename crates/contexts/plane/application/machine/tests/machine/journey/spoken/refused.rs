// SPDX-License-Identifier: Apache-2.0
//! What the machine answers in the wire's words an act the plane refused, with its reason and the
//! guard that refused, once what fell due on its author's own facts is recorded, a `rule` of the
//! reserved role `owner` among them, and one past the rate, `rate` by the guard `rate`; and a retry
//! under an act's id, answered the receipt the act was recorded with. The refusals of an act a
//! runtime that a newer start replaced makes are in `refused/under.rs`, and what a machine tells
//! its host of each act it refuses in `refused/told.rs`.

use kernel::acts::Stated;
use kernel::shape::ledger::{Outcome, Time};
use kernel::shape::parties::Author;
use kernel::shape::rules::{Bound, Line};
use munus_machine::{Acted, Admission, Failed, Standing};
use store::Error;
use store_suite::Point as Lost;
use wire::{Natural, Refusal, Text};

use super::{Names, receipt, spoken};
use crate::space::{DAY, World, agent, declare, declare_for, name, register, take};

mod told;
mod under;

/// A space whose owner declared `agent` as `declared` states it, where `bo` and `ana` each took a
/// seat, with the lines `standing`.
fn declared_as(place: &str, standing: Vec<Standing>, declared: Stated) -> World {
    let mut world = World::new(place, standing);
    for (who, stated) in [
        ("owner", declared),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// A space whose owner declared `agent`, where `bo` and `ana` each took a seat, with the lines
/// `standing`.
fn registered(place: &str, standing: Vec<Standing>) -> World {
    declared_as(place, standing, declare())
}

/// The lines of a space where the guard named `guard` allows one message in `window`, and
/// `repeats` stands at its default.
fn one_in(guard: &str, window: u64) -> Vec<Standing> {
    (Standing::defaults().into_iter())
        .filter(|standing| standing.guard == name("repeats") || standing.guard == name(guard))
        .map(|standing| {
            if standing.guard == name(guard) {
                Standing {
                    guard: standing.guard,
                    line: Line {
                        bound: Bound::PerWindow {
                            count: 1,
                            window: Time(window),
                        },
                    },
                }
            } else {
                standing
            }
        })
        .collect()
}

/// The line of ana's send of `text` to `agent/bo` under the id `id`.
fn sending(id: &str, text: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{text}"}}"#
    )
}

/// A refusal carries its reason, the kernel's code, and the guard that refused, where one did.
///
/// Scenario: through the machine, in a space whose limit for a pair is one message a day (§6.7),
/// where the owner declared `agent` and bo and ana registered: ana sends `one` to `agent/bo` under
/// `a1`; then `two` under `a2`; then `three` under `a1` again; bo takes the first task and pulls it
/// into the turn `u`; an hour later, when the turn has ended (§10), bo attends `u`.
///
/// Expected behavior:
/// - the first send is answered its receipt, naming `task-1`, admitted;
/// - the second is refused `pair`, of the code `refused`, by the guard `limit for a pair`, at its
///   line, `1/1d`, with no second it is admitted from: a pair's count may hold a send its
///   author may not read;
/// - the third is refused `id_conflict`, by no guard: another act under an id one is recorded
///   under, naming under `recorded` the task `task-1` that act opened, as a retry of it would see
///   it (§8.1, step 2; §9, clause 3);
/// - the attend is refused `turn_ended`, by no guard;
/// - each refusal carries the wire's message and fix of its reason;
/// - the details of the `id_conflict` are `{"recorded":"task-1"}` alone.
#[test]
fn a_refusal_carries_its_reason_and_the_guard_that_refused() {
    let world = registered("spoken-refused", one_in("limit for a pair", DAY));
    let first = sending("a1", "one");

    let sent = spoken(&world, "ana", &first);
    let past = spoken(&world, "ana", &sending("a2", "two"));
    let conflict = spoken(&world, "ana", &sending("a1", "three"));
    let take =
        r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let taken = spoken(&world, "bo", take);
    world
        .pull("bo", crate::space::agent("bo"), "u", &["task-1"])
        .unwrap();
    world.at(3_600);
    let attend = r#"{"id":"b2","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
    let ended = spoken(&world, "bo", attend);

    assert_eq!(
        sent,
        Ok(Acted::Receipt(receipt(&first, Names::Task("task-1"))))
    );
    assert_eq!(
        past,
        Ok(Acted::Refused {
            refusal: Refusal::pair().at_line(&Text::new("1/1d").unwrap(), None),
            rule: Some(Text::new("limit for a pair").unwrap()),
        })
    );
    assert_eq!(
        conflict,
        Ok(Acted::Refused {
            refusal: Refusal::id_conflict(Some(&Text::new("task-1").unwrap())),
            rule: None,
        })
    );
    assert!(matches!(taken, Ok(Acted::Receipt(_))), "{taken:?}");
    assert_eq!(
        ended,
        Ok(Acted::Refused {
            refusal: Refusal::turn_ended(),
            rule: None,
        })
    );
    let Ok(Acted::Refused { refusal, .. }) = &past else {
        panic!("the second send was not refused: {past:?}");
    };
    assert_eq!(
        (
            refusal.code(),
            refusal.reason(),
            refusal.message(),
            refusal.fix()
        ),
        (
            wire::Code::Refused,
            &wire::Open::Known(wire::Reason::Pair),
            wire::Reason::Pair.message(),
            wire::Reason::Pair.fix()
        )
    );
    let Ok(Acted::Refused { refusal, .. }) = &conflict else {
        panic!("the third send was not refused: {conflict:?}");
    };
    assert_eq!(
        serde_json::to_value(refusal.details()).unwrap(),
        serde_json::json!({ "recorded": "task-1" })
    );
}

/// A take of a task that has ended is refused `closed`, the wire's reason of that name, once the
/// plane counted it.
///
/// Scenario: through the machine, where the owner declared `agent` and bo and ana registered, ana
/// sent `status?` to `agent/bo` and canceled it, and bo takes `task-1`, as `{"seat":"agent/bo"}`:
/// the kernel refuses it `closed` (§8.1), by no guard; nothing has fallen due on bo's facts. Then
/// bo makes the same take by hand, under another id.
///
/// Expected behavior:
/// - the take is refused `closed`, under the code `refused`, by no guard;
/// - the one made by hand is refused `closed`, the second refusal of its code and author counted,
///   so the first was counted too;
/// - the ledger holds the five entries before them, and nothing else.
#[test]
fn a_take_of_a_task_that_has_ended_is_refused_closed() {
    let mut world = registered("spoken-closed", crate::space::lines());
    let cancel =
        r#"{"id":"a2","act":"cancel","as":{"seat":"agent/ana"},"declared":[["task","task-1"]]}"#;
    for line in [&sending("a1", "status?"), cancel] {
        assert!(matches!(spoken(&world, "ana", line), Ok(Acted::Receipt(_))));
    }
    let take_1 =
        r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;

    let refused = spoken(&world, "bo", take_1);
    let by_hand = world.act("bo", Some(agent("bo")), take("task-1"));

    assert_eq!(
        refused,
        Ok(Acted::Refused {
            refusal: Refusal::closed(),
            rule: None
        })
    );
    assert_eq!(Refusal::closed().code(), wire::Code::Refused);
    let Ok(Admission::Refused {
        verdict, counted, ..
    }) = by_hand
    else {
        panic!("the take made by hand was not refused: {by_hand:?}");
    };
    let code = (verdict.act.err()).map(|refusal| refusal.code.0);
    assert_eq!((code.as_deref(), counted), (Some("closed"), 2));
    assert_eq!(world.ledger().len(), 5);
}

/// The role name `owner` is reserved: a `rule` that declares it is refused `built_in`, whoever
/// makes it, so that no principal takes the scope's owner's seat and reads what is served to it.
///
/// Scenario: through the machine, where the owner declared `agent` and bo and ana registered: the
/// owner, and then bo as `{"seat":"agent/bo"}`, each declare through the wire a role named
/// `owner`, any principal eligible, its seats its keys; then bo takes the seat `owner/work`, made
/// as that seat.
///
/// Expected behavior:
/// - each `rule` is answered the refusal `built_in`, by no guard;
/// - the take of `owner/work` is answered no receipt;
/// - the ledger holds the three entries before them, and nothing else.
#[test]
fn a_rule_that_declares_the_role_owner_is_refused_built_in_whoever_makes_it() {
    let world = registered("spoken-owner-reserved", crate::space::lines());
    let declared = r#"["owner",["eligible","any"],["scope","key"]]"#;
    let by_owner = format!(r#"{{"id":"o2","act":"rule","as":"owner","declared":{declared}}}"#);
    let by_bo =
        format!(r#"{{"id":"b1","act":"rule","as":{{"seat":"agent/bo"}},"declared":{declared}}}"#);
    let seat = r#"{"id":"b2","act":"take","as":{"seat":"owner/work"},"declared":["owner/work"]}"#;

    let rules = [("owner", &by_owner), ("bo", &by_bo)].map(|(who, line)| spoken(&world, who, line));
    let taken = spoken(&world, "bo", seat);

    let built_in = Ok(Acted::Refused {
        refusal: Refusal::built_in(),
        rule: None,
    });
    assert_eq!(rules, [built_in.clone(), built_in]);
    assert!(!matches!(taken, Ok(Acted::Receipt(_))), "{taken:?}");
    assert_eq!(world.ledger().len(), 3);
}

/// A message past the rate is refused `rate`, by the guard `rate`, as the wire's registry words it.
///
/// Scenario: through the machine, in a space whose rate is one message an hour (§6.7), where the
/// owner declared `agent` and bo and ana registered: ana sends `one` to `agent/bo` under `a1`, then
/// `two` under `a2`; the kernel refuses the second `rate`, by the guard `rate`.
///
/// Expected behavior:
/// - the first send is answered its receipt, naming `task-1`, admitted;
/// - the second is refused `rate`, of the code `refused`, by the guard `rate`, with the wire's
///   message and fix of its reason, never as not built, at its line, `1/1h`, admitted from 3600,
///   an hour after the first.
#[test]
fn a_message_past_the_rate_is_refused_rate_by_the_guard_rate() {
    let world = registered("spoken-rate", one_in("rate", 3_600));
    let first = sending("a1", "one");

    let sent = spoken(&world, "ana", &first);
    let past = spoken(&world, "ana", &sending("a2", "two"));

    assert_eq!(
        sent,
        Ok(Acted::Receipt(receipt(&first, Names::Task("task-1"))))
    );
    assert_eq!(
        past,
        Ok(Acted::Refused {
            refusal: Refusal::rate()
                .at_line(&Text::new("1/1h").unwrap(), Some(Natural::from(3_600))),
            rule: Some(Text::new("rate").unwrap()),
        })
    );
}

/// A message that repeats one still unattended is refused `repeat`, by the guard `repeats`.
///
/// Scenario: through the machine, in a space where `repeats` stands at its default, a window of a
/// day (§6.7), where the owner declared `agent` and bo and ana registered: ana sends `status?` to
/// `agent/bo` under `a1`, then sends it again under `a2`, as a client that resends under another
/// id does, while the first is still unattended.
///
/// Expected behavior:
/// - the first is answered its receipt, naming `task-1`, admitted;
/// - the second is refused `repeat`, of the code `refused`, by the guard `repeats`, naming
///   `agent/bo`, the one address that holds the first, with the wire's message and fix of its
///   reason;
/// - the ledger holds the first send's entry, after the three before it, and none of the second.
#[test]
fn a_message_that_repeats_one_still_unattended_is_refused_repeat_by_the_guard_repeats() {
    let world = registered("spoken-repeat", crate::space::lines());
    let first = sending("a1", "status?");

    let sent = spoken(&world, "ana", &first);
    let again = spoken(&world, "ana", &sending("a2", "status?"));

    assert_eq!(
        sent,
        Ok(Acted::Receipt(receipt(&first, Names::Task("task-1"))))
    );
    assert_eq!(
        again,
        Ok(Acted::Refused {
            refusal: Refusal::repeat(&Text::new("agent/bo").unwrap(), &Natural::from(1)),
            rule: Some(Text::new("repeats").unwrap()),
        })
    );
    let Ok(Acted::Refused { refusal, .. }) = &again else {
        panic!("the resend was not refused: {again:?}");
    };
    assert_eq!(
        (refusal.code(), refusal.message(), refusal.fix()),
        (
            wire::Code::Refused,
            wire::Reason::Repeat.message(),
            wire::Reason::Repeat.fix()
        )
    );
    let ids: Vec<String> = (world.ledger().iter())
        .map(|entry| entry.id.0.clone())
        .collect();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids.last().map(String::as_str), Some("a1"));
}

/// An act refused once its author's own hold ended on its way records that end and not the act,
/// and is answered its refusal.
///
/// Scenario: through the machine, where the owner declared `agent` with holds that end 100 after
/// their take, and bo and ana registered at 0; at 200, when bo's hold has ended and no entry yet
/// says so, bo attends, as `{"seat":"agent/bo"}`, the turn `u`.
///
/// Expected behavior:
/// - the attend is refused `not_holder`, by no guard;
/// - the ledger holds the three entries before it, then the plane's end of bo's hold `hold-1`,
///   due at 100, which fell due on his own facts on the act's way (§8.1, step 4), and no entry of
///   the attend.
#[test]
fn an_act_refused_once_its_author_s_hold_ended_records_that_end_and_not_the_act() {
    let world = declared_as(
        "spoken-lapsed",
        crate::space::lines(),
        declare_for(Some(100)),
    );
    world.at(200);
    let attend_u = r#"{"id":"b1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;

    let refused = spoken(&world, "bo", attend_u);

    assert_eq!(
        refused,
        Ok(Acted::Refused {
            refusal: Refusal::not_holder(),
            rule: None,
        })
    );
    let ledger = world.ledger();
    let recorded: Vec<(&str, Outcome, bool)> = (ledger.iter().skip(3))
        .map(|entry| {
            let plane = matches!(entry.author, Author::Plane(_));
            (entry.id.0.as_str(), entry.outcome, plane)
        })
        .collect();
    assert_eq!(
        recorded,
        [("end:hold-1:1", Outcome::Applied { due: Time(100) }, true)]
    );
    assert_eq!(ledger.len(), 4);
}

/// A retry under an act's id is answered the receipt the act was recorded with, whether its first
/// answer came or was lost.
///
/// Scenario: through the machine, where the owner declared `agent` and bo and ana registered, ana
/// sends `status?` to `agent/bo` under `a1`, and its answer is lost on the way back (the suite's
/// `BeforeTheAnswer`); she makes the same act again under `a1`, twice.
///
/// Expected behavior:
/// - the first is answered unsure, with the store's `Unavailable`;
/// - each retry is answered the receipt naming `task-1`, admitted, the same both times;
/// - the ledger holds the send's entry once.
#[test]
fn a_retry_under_an_act_s_id_is_answered_the_receipt_it_was_recorded_with() {
    let world = registered("spoken-retry", crate::space::lines());
    let line = sending("a1", "status?");
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let first = spoken(&world, "ana", &line);
    let again = spoken(&world, "ana", &line);
    let once_more = spoken(&world, "ana", &line);

    let recorded = Acted::Receipt(receipt(&line, Names::Task("task-1")));
    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(again, Ok(recorded.clone()));
    assert_eq!(once_more, Ok(recorded));
    assert_eq!(world.ledger().len(), 4);
}
