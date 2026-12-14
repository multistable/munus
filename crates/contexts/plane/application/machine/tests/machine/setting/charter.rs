// SPDX-License-Identifier: Apache-2.0
//! A start's charter through the machine: each role the space lacks declared, and each it holds
//! otherwise amended, by the owner's own `rule`, under an id that carries the charter's digest
//! and the revision the start read; a role the charter leaves out kept; a charter applied again
//! once another changed its role made anew; a role no `rule` can make stand refused before
//! anything is written; and a role another principal declared amended by the owner.

use munus_machine::Admission;
use munus_machine::speak::{Change, Changed, Charted};
use wire::{Act, Text};

use crate::space::{World, answered, declare, register};

/// A role matched exactly, no lease, its seats its keys, any principal eligible.
const EXACT: &str = r#"["eligible","any"],["lease","none"],["match","exact"],["scope","key"]"#;

/// The same role matched by prefix.
const PREFIX: &str = r#"["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]"#;

/// A role matched by prefix, no lease, no scope, any principal eligible.
const UNSCOPED: &str = r#"["eligible","any"],["lease","none"],["match","prefix"]"#;

/// The owner's `rule` of `role` stating `pairs`, as a charter makes it before the start names it.
fn rule(role: &str, pairs: &str) -> Act {
    let line =
        format!(r#"{{"id":"charter","act":"rule","as":"owner","declared":["{role}",{pairs}]}}"#);
    serde_json::from_str(&line).unwrap()
}

/// The digest of a charter, its 64 digits each `digit`.
fn digest(digit: &str) -> String {
    format!("sha256:{}", digit.repeat(64))
}

/// What the machine makes of the charter of digest `digit`'s and of `rules`.
fn charted(world: &World, digit: &str, rules: &[Act]) -> Charted {
    answered(world.machine.chartered(&digest(digit), rules)).unwrap()
}

/// The text `words`.
fn text(words: &str) -> Text {
    Text::new(words).unwrap()
}

/// The change to `role` that the charter of digest `digit`'s made, read at `revision`.
fn changed(role: &str, change: Change, digit: &str, revision: u64) -> Changed {
    Changed {
        role: text(role),
        change,
        id: text(&format!("charter:{}:{role}:{revision}", digit.repeat(64))),
    }
}

/// What came of a charter where every role stood: the changes, and the extras by name.
fn stood(changed: Vec<Changed>, extra: &[&str]) -> Charted {
    Charted::Stood {
        changed,
        extra: extra.iter().map(|name| text(name)).collect(),
    }
}

/// The id of each entry of the space's ledger, in order.
fn ids(world: &World) -> Vec<String> {
    world
        .ledger()
        .iter()
        .map(|entry| entry.id.0.clone())
        .collect()
}

/// A charter declares each role the space lacks, each under an id that carries its digest, its
/// role and the revision it read; applied again, it finds each standing and writes nothing.
///
/// Scenario: a space the machine made, which holds no role; the charter of `a`'s digest declaring
/// `agent`, matched exactly, its seats its keys, and `runner`, matched by prefix with no scope;
/// then the same charter again.
///
/// Expected behavior:
/// - the first declares `agent` and `runner`, each under `charter:<a's 64 digits>:<role>:0`,
///   and names no extra;
/// - the ledger holds those two entries, in that order, and nothing else;
/// - the second changes nothing and names no extra, and the ledger holds the same two.
#[test]
fn a_charter_declares_each_role_the_space_lacks_and_writes_nothing_once_they_stand() {
    let world = World::new("charter-declared", Vec::new());
    let rules = [rule("agent", EXACT), rule("runner", UNSCOPED)];

    let first = charted(&world, "a", &rules);
    let after_first = ids(&world);
    let second = charted(&world, "a", &rules);

    let declared = |role| changed(role, Change::Declared, "a", 0);
    assert_eq!(
        first,
        stood(vec![declared("agent"), declared("runner")], &[])
    );
    let made: Vec<String> = ["agent", "runner"]
        .map(|role| declared(role).id.as_str().to_owned())
        .to_vec();
    assert_eq!(after_first, made);
    assert_eq!(second, stood(Vec::new(), &[]));
    assert_eq!(ids(&world), made);
}

/// A role the space holds that the charter leaves out is named an extra and kept as it stands,
/// while a role the charter names that the space lacks is declared.
///
/// Scenario: a space where the owner declared `agent` with its own `rule`, `act-1`; then the
/// charter of `a`'s digest naming `runner` alone.
///
/// Expected behavior:
/// - the charter declares `runner` under `charter:<a's 64 digits>:runner:1`, and names `agent`
///   an extra;
/// - the ledger holds the owner's `act-1`, then the charter's one entry, and no other.
#[test]
fn a_role_the_charter_leaves_out_is_named_an_extra_and_kept() {
    let mut world = World::new("charter-extra", Vec::new());
    let owners = world.act("owner", None, declare());

    let charter = charted(&world, "a", &[rule("runner", UNSCOPED)]);

    assert!(matches!(owners, Ok(Admission::Landed { .. })), "{owners:?}");
    let runner = changed("runner", Change::Declared, "a", 1);
    assert_eq!(ids(&world), ["act-1", runner.id.as_str()]);
    assert_eq!(charter, stood(vec![runner], &["agent"]));
}

/// A charter applied again after another changed its role amends it anew, under the id of the
/// later revision it read, never answered as its first `rule` was.
///
/// Scenario: a space the machine made; the charter of `a`'s digest declaring `agent` matched
/// exactly; the charter of `b`'s digest, the same role matched by prefix; the first charter again;
/// and the first once more.
///
/// Expected behavior:
/// - `a`'s declares `agent` read at 0; `b`'s amends it read at 1; `a`'s amends it again read at 2,
///   an id of its own; and the last changes nothing;
/// - the ledger holds the three entries, under those three ids, in that order.
#[test]
fn a_charter_applied_again_after_another_changed_its_role_amends_it_anew() {
    let world = World::new("charter-again", Vec::new());

    let first = charted(&world, "a", &[rule("agent", EXACT)]);
    let other = charted(&world, "b", &[rule("agent", PREFIX)]);
    let again = charted(&world, "a", &[rule("agent", EXACT)]);
    let last = charted(&world, "a", &[rule("agent", EXACT)]);

    let made = [
        changed("agent", Change::Declared, "a", 0),
        changed("agent", Change::Amended, "b", 1),
        changed("agent", Change::Amended, "a", 2),
    ];
    assert_eq!(
        [first, other, again],
        made.clone().map(|changed| stood(vec![changed], &[]))
    );
    assert_eq!(last, stood(Vec::new(), &[]));
    assert_eq!(
        ids(&world),
        made.map(|changed| changed.id.as_str().to_owned())
    );
}

/// A role whose seats are its keys refuses a charter that says it has no scope, naming the scope,
/// before any `rule` of the charter is made.
///
/// Scenario: a space where `app:a`'s first take of `agent/a` declared `agent`, its seats its keys;
/// then the charter of `a`'s digest declaring `runner`, then `agent` with no scope.
///
/// Expected behavior:
/// - the charter is refused at `agent`, its cause naming `scope = "key"`;
/// - the ledger holds the take alone: `runner` was not declared.
#[test]
fn a_role_no_rule_can_make_stand_refuses_the_charter_before_anything_is_written() {
    let mut world = World::new("charter-keyed", Vec::new());
    let taken = world.act("app:a", None, register("a"));

    let charter = charted(
        &world,
        "a",
        &[rule("runner", UNSCOPED), rule("agent", UNSCOPED)],
    );

    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
    let Charted::Refused { role, cause } = charter else {
        panic!("not refused: {charter:?}");
    };
    assert_eq!(role.as_str(), "agent");
    assert!(cause.as_str().contains("`scope = \"key\"`"), "{cause:?}");
    assert_eq!(ids(&world), ["act-1"]);
}

/// The owner's charter amends a role another principal declared, so that a principal its
/// declaration left out may take its seats.
///
/// Scenario: a space where `app:a`'s first take of `agent/a` declared `agent` for its declarer
/// alone; `app:b` takes `agent/b`; then the charter of `a`'s digest declaring `agent` matched
/// exactly, its seats its keys, any principal eligible; and `app:b` takes `agent/b` again.
///
/// Expected behavior:
/// - `app:b`'s first take is refused;
/// - the charter amends `agent`, read at 1, as the owner;
/// - `app:b`'s take then lands.
#[test]
fn the_owner_s_charter_amends_a_role_another_principal_declared() {
    let mut world = World::new("charter-another", Vec::new());
    let first = world.act("app:a", None, register("a"));
    let refused = world.act("app:b", None, register("b"));

    let charter = charted(&world, "a", &[rule("agent", EXACT)]);
    let taken = world.act("app:b", None, register("b"));

    assert!(matches!(first, Ok(Admission::Landed { .. })), "{first:?}");
    assert!(
        matches!(refused, Ok(Admission::Refused { .. })),
        "{refused:?}"
    );
    let amended = changed("agent", Change::Amended, "a", 1);
    assert_eq!(charter, stood(vec![amended], &[]));
    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
}

/// A `rule` the plane refuses refuses the charter at its role, naming the code it was refused
/// with, and the roles before it stay declared.
///
/// Scenario: a space the machine made; the charter of `a`'s digest declaring `agent`, then
/// `owner`, the scope's built-in role, which no settings name but a charter's `rule` can.
///
/// Expected behavior:
/// - the charter is refused at `owner`, its cause `built_in`;
/// - the ledger holds `agent`'s entry alone.
#[test]
fn a_rule_the_plane_refuses_refuses_the_charter_naming_its_code() {
    let world = World::new("charter-refused", Vec::new());

    let charter = charted(&world, "a", &[rule("agent", EXACT), rule("owner", EXACT)]);

    let refused = Charted::Refused {
        role: text("owner"),
        cause: text("built_in"),
    };
    assert_eq!(charter, refused);
    let agent = changed("agent", Change::Declared, "a", 0);
    assert_eq!(ids(&world), [agent.id.as_str()]);
}
