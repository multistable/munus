// SPDX-License-Identifier: Apache-2.0
//! The fix of the refusal `built_in`, of an act on the scope's built-in role, `owner` (§6.1): its
//! words, and what comes of whoever does what they say where the machine reads the act from the
//! wire: a `rule` that declares a role so named, made by an agent at work or by the space's owner.
//! A first registration in an empty charter stops before the plane decides it, since the machine
//! answers no question of the roles that stand; and a `take` of a seat of a role `owner` meets the
//! refusal only where a store holds such a role, which no act declares: the kernel's tests hold
//! both. The fix gives the act up and takes no seat, so nothing its maker had is lost, and the
//! owner's seat stays the owner's.

use wire::{Reason, Refusal};

use super::{assert_in_hand, at_a_held_seat, his, ids, refused_as};
use crate::space::declare;

/// The message, the causes and the fix of `built_in` are these words.
///
/// Scenario: the refusal `built_in` as the wire makes it, and its reason. The tests below give the
/// act up, as the fix says, so a change to its words is a change to what those tests must do.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_built_in_are_these_words() {
    let refusal = Refusal::built_in();

    assert_eq!(
        (refusal.message(), Reason::BuiltIn.causes(), refusal.fix()),
        (
            "The act would declare or amend a role named `owner`, the scope's built-in role, or take or offer one of its seats.",
            "A `rule` named its role `owner`, whether or not the space holds one; a `register` that would declare its role, where the space's owner has declared none and its principal none, was at `owner/<key>`; or a `take` or an `assign` named a seat of a role `owner` that the space already holds, as a store written by an earlier version of `munus` may. The client may have meant to act as the space's owner, which the owner does as `owner`, with no seat.",
            "Give the act up: made again, under any id, by anyone, it never lands.",
        )
    );
}

/// The `rule` that declares a role named `owner` as `declared` lists it, made as `made_as`.
fn rule(made_as: &str, declared: &str) -> String {
    format!(r#"{{"id":"r1","act":"rule","as":{made_as},"declared":[{declared}]}}"#)
}

/// An agent at work, or the space's owner, refused `built_in` for a `rule` that declares a role
/// named `owner`, gives the act up, and keeps all it has.
///
/// Scenario: bo attends `agent/bo` by his second registration, with the turn `u` open, `lock/r`
/// held by his seat, and `task-1` and `task-3` in hand. In a space of its own each time, a `rule`
/// declares through the wire a role named `owner` (§3.2, §6.1), naming the role alone, and again
/// with any principal eligible and its seats its keys: made by bo as `agent/bo`, and by the owner
/// as `owner`. Each gives the act up, as the fix says.
///
/// Expected behavior:
/// - each is refused `built_in`, by no guard;
/// - the ledger gains nothing: no role named `owner` is declared, and no seat is taken;
/// - bo's registration, his turn, still open, `task-1` and his seat's hold of `lock/r` read as they
///   did before;
/// - `task-1` and `task-3` are in his hand.
#[test]
fn whoever_is_refused_built_in_for_a_rule_gives_the_act_up_and_keeps_all_it_has() {
    let declared = [
        r#""owner""#,
        r#""owner",["eligible","any"],["scope","key"]"#,
    ];
    let makers = [("bo", r#"{"seat":"agent/bo"}"#), ("owner", r#""owner""#)];
    let cases = makers
        .into_iter()
        .flat_map(|maker| declared.into_iter().map(move |names| (maker, names)));

    for (at, ((who, made_as), names)) in cases.enumerate() {
        let world = at_a_held_seat(&format!("followed-built-in-{at}"), declare());
        let had = his(&world, "hold-2", "u", Some("hold-5"));
        let recorded = ids(&world);
        let line = rule(made_as, names);

        refused_as(&world, who, &line, Refusal::built_in());

        assert_eq!(ids(&world), recorded, "{line}");
        let has = his(&world, "hold-2", "u", Some("hold-5"));
        assert_eq!(has, had, "{line}");
        assert_in_hand(&world, "task-3", &line);
        assert_in_hand(&world, "task-1", &line);
    }
}
