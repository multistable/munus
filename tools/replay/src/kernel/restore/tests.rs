// SPDX-License-Identifier: Apache-2.0
//! A backup and a restore: what each records, the place the restore's entries take, and the counts
//! of the ids made that a restore puts back and those it keeps.

use kernel::shape::ledger::Id;
use serde_json::{Map, Value, json};

use crate::driver::{Built, Driver, Observation};
use crate::kernel::{Kernel, KernelDriver};

/// Returns a step of the kit, as a map.
fn step(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

/// Returns the space after `steps`, each taken by the kernel's driver from a fresh space under the
/// default settings, with the observation of the last.
fn after(steps: &[Value]) -> (Kernel, Option<Observation>) {
    let mut space = crate::kernel::tests::after(&Map::new(), &[]);
    let mut last = None;
    for one in steps {
        let Ok(Built::Answered((next, observed))) = KernelDriver.step(space, &step(one)) else {
            panic!("the step {one} was not taken");
        };
        space = next;
        last = Some(observed);
    }
    (space, last)
}

/// The steps of a space where ana attends her agent's seat, then a backup, then bo takes his and
/// ana sends him `x`, which the backup does not hold.
fn backed_up() -> Vec<Value> {
    vec![
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role",
               "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
        json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
        json!({"do": "backup"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
        json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo",
               "content": "x"}),
    ]
}

/// Each entry the observation spells, as its generation, revision, act and what it states.
fn spelled(observed: &Observation) -> Vec<(Value, Value, Value, Value)> {
    (observed.entries.iter())
        .map(|entry| {
            let field = |key: &str| entry.get(key).cloned().unwrap_or(Value::Null);
            (
                field("generation"),
                field("revision"),
                field("act"),
                field("declared"),
            )
        })
        .collect()
}

/// A backup records nothing and moves nothing of the state; a field it does not know is not built.
///
/// Scenario: ana attends her agent's seat; then a backup, and a backup that states a field (§9,
/// clause 4).
///
/// Expected behavior:
/// - the backup is `ok`, appends no entry, and leaves the state as it was;
/// - the one that states a field is not built, naming it.
#[test]
fn a_backup_records_nothing() {
    let steps = backed_up();
    let (before, _) = after(&steps[..2]);

    let (copied, observed) = after(&steps[..3]);
    let odd = KernelDriver.step(before.clone(), &step(&json!({"do": "backup", "to": "x"})));

    let observed = observed.expect("an observation");
    assert_eq!(
        (observed.outcome.as_str(), observed.entries.len()),
        ("ok", 0)
    );
    assert_eq!(copied.state, before.state);
    let Ok(Built::NotBuilt(what)) = odd else {
        panic!("a backup with a field was taken: {odd:?}");
    };
    assert!(what.contains("`to`"), "{what}");
}

/// A restore puts back the copy and records its own entry past every revision issued before it,
/// one generation on, then the end of each hold the copy holds live.
///
/// Scenario: the space of `backed_up`, whose last entry is at revision 4 of generation 1, and whose
/// backup was taken after revision 2; then a restore (§1.1; §9, clause 4).
///
/// Expected behavior:
/// - `ok`, with the restore's entry at revision 5 of generation 2, stating 2, then the end of
///   ana's registration at 6, stating `generation`;
/// - the state holds ana's registration alone: bo's and the task ana sent are gone with what the
///   copy does not hold.
#[test]
fn a_restore_records_its_entry_past_every_revision_issued_then_each_end() {
    let mut steps = backed_up();
    steps.push(json!({"do": "restore"}));

    let (restored, observed) = after(&steps);

    let observed = observed.expect("an observation");
    assert_eq!(observed.outcome, "ok");
    assert_eq!(
        spelled(&observed),
        [
            (json!(2), json!(5), json!("restore"), json!([2])),
            (json!(2), json!(6), json!("end"), json!(["generation"])),
        ]
    );
    let ids: Vec<&str> = (restored.state.facts.keys())
        .map(|id| id.0.as_str())
        .collect();
    assert_eq!(ids, ["hold-1"]);
}

/// After a restore a hold's id is counted as the copy counted it, so a take may make one again,
/// and every other id the plane makes goes on from where it stood.
///
/// Scenario: the space of `backed_up`, in which bo's take made `hold-2` and ana's send `task-1`
/// after the backup; a restore; then cy takes her agent's seat and ana, taking hers again, sends
/// cy `x` (§9, clause 3).
///
/// Expected behavior:
/// - cy's registration is `hold-2`, the id the restore lost, made again;
/// - ana's new registration is `hold-3`;
/// - the task ana sends is `task-2`, and `task-1` is never made again.
#[test]
fn a_restore_counts_a_holds_id_with_the_copy_and_every_other_outside_it() {
    let mut steps = backed_up();
    steps.extend([
        json!({"do": "restore"}),
        json!({"do": "act", "act": "take", "by": "cy", "as": null, "seat": "agent/cy"}),
        json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
        json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/cy",
               "content": "x"}),
    ]);

    let (space, _) = after(&steps);

    let ids: Vec<&str> = space.state.facts.keys().map(|id| id.0.as_str()).collect();
    for made in ["hold-2", "hold-3", "task-2"] {
        assert!(ids.contains(&made), "{made} not made: {ids:?}");
    }
    assert!(!space.state.facts.contains_key(&Id("task-1".to_owned())));
}

/// A take the plane refuses makes no hold, so a hold's id stays counted as the ledger holds it:
/// after a restore the next take admitted makes the id the restore lost, however many takes were
/// refused before it.
///
/// Scenario: ana attends her agent's seat; a backup; bo's take of ana's seat is refused `full`,
/// and bo takes his own; a restore, which loses bo's hold; then cy twice takes a seat as one she
/// does not attend, refused `not_holder`, and then takes her agent's seat (§9, clause 3: a hold's
/// id is kept with the ledger, so a restore may make it again).
///
/// Expected behavior:
/// - each refused take is refused, and bo's and cy's own takes are admitted;
/// - cy's registration is bo's hold's id, which the restore lost, made again.
#[test]
fn a_refused_take_makes_no_hold_so_the_next_after_a_restore_is_the_one_it_lost() {
    let rule = json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role",
                      "name": "agent", "declaration": {"scope": "key", "eligible": "any"}});
    let take = |by: &str, seat: &str| json!({"do": "act", "act": "take", "by": by, "as": null, "seat": seat});
    let astray = json!({"do": "act", "act": "take", "by": "cy", "as": "agent/zed",
                        "seat": "agent/cy"});
    let before = [rule, take("ana", "agent/ana"), json!({"do": "backup"})];
    let lost = [take("bo", "agent/ana"), take("bo", "agent/bo")];
    let again = [
        json!({"do": "restore"}),
        astray.clone(),
        astray,
        take("cy", "agent/cy"),
    ];

    let observed: Vec<Observation> = (1..=lost.len() + again.len())
        .map(|n| {
            let steps: Vec<Value> = (before.iter().chain(&lost).chain(&again))
                .take(before.len() + n)
                .cloned()
                .collect();
            after(&steps).1.expect("an observation")
        })
        .collect();

    let outcomes: Vec<(&str, Option<&Value>)> = (observed.iter())
        .map(|one| {
            let code = one.refusal.as_ref().and_then(|refusal| refusal.get("code"));
            (one.outcome.as_str(), code)
        })
        .collect();
    let (full, not_holder) = (json!("full"), json!("not_holder"));
    assert_eq!(
        outcomes,
        [
            ("refused", Some(&full)),
            ("admitted", None),
            ("ok", None),
            ("refused", Some(&not_holder)),
            ("refused", Some(&not_holder)),
            ("admitted", None)
        ]
    );
    assert!(observed[1].receipt.is_some(), "{:?}", observed[1]);
    assert_eq!(observed[5].receipt, observed[1].receipt);
}

/// A restore with no backup before it, and one that states a field, are not built.
///
/// Scenario: ana attends her agent's seat and no backup was taken; a restore; and, after a backup,
/// a restore that states a field (§9, clause 4).
///
/// Expected behavior:
/// - each is not built, in words that say why.
#[test]
fn a_restore_with_no_backup_or_a_field_is_not_built() {
    let steps = backed_up();
    let (bare, _) = after(&steps[..2]);
    let (copied, _) = after(&steps[..3]);

    let none = KernelDriver.step(bare, &step(&json!({"do": "restore"})));
    let odd = KernelDriver.step(copied, &step(&json!({"do": "restore", "to": "x"})));

    let (Ok(Built::NotBuilt(none)), Ok(Built::NotBuilt(odd))) = (none, odd) else {
        panic!("a restore was taken");
    };
    assert!(none.contains("no backup"), "{none}");
    assert!(odd.contains("`to`"), "{odd}");
}

/// What a resource has seen is kept outside the copy, as the tokens issued are: a resource that saw
/// a token after the backup still refuses an older token after the restore.
///
/// Scenario: ana holds the one place of `lock/a`; a backup; ana releases it and bo takes it, and
/// shows his token at `repo`, which accepts it; the copy is put back; then ana shows at `repo` the
/// token she was issued before the backup (§3.3, rule 3; §9, clause 4).
///
/// Expected behavior:
/// - bo's token is accepted, and ana's, older, is refused after the restore.
#[test]
fn a_resource_that_saw_a_token_after_the_backup_refuses_an_older_one_after_the_restore() {
    let steps = [
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role",
               "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
        json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role",
               "name": "lock", "declaration": {"places": 1}}),
        json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "seat": "lock/a"}),
        json!({"do": "backup"}),
        json!({"do": "act", "act": "release", "by": "ana", "as": "agent/ana", "hold": "hold-3"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": "agent/bo", "seat": "lock/a"}),
    ];
    let (space, taken) = after(&steps);
    let receipt = |observed: Option<Observation>| observed.and_then(|seen| seen.receipt);
    let lock = receipt(taken);
    let shown = |space: Kernel, by: &str, hold: &str| {
        let showing = json!({"do": "resource", "by": by, "hold": hold, "resource": "repo"});
        let Ok(Built::Answered(answered)) = KernelDriver.step(space, &step(&showing)) else {
            panic!("{by} did not show a token for {hold}");
        };
        answered
    };

    let (space, by_bo) = shown(space, "bo", "hold-4");
    let Ok(Built::Answered((space, _))) =
        KernelDriver.step(space, &step(&json!({"do": "restore"})))
    else {
        panic!("the restore was not taken");
    };
    let (_, by_ana) = shown(space, "ana", "hold-3");

    assert_eq!(lock, Some(json!({"ref": "hold-4"})));
    assert_eq!(by_bo.receipt, Some(json!({"accepted": true})));
    assert_eq!(by_ana.receipt, Some(json!({"accepted": false})));
}
