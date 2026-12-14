// SPDX-License-Identifier: Apache-2.0
//! A start's charter through the machine: each role the space lacks declared, and each it holds
//! otherwise amended, by the owner's own `rule`, under an id that carries the charter's digest
//! and the revision the start read; a role the charter leaves out kept; a charter applied again
//! once another changed its role made anew; a role no `rule` can make stand, and a `rule` the
//! machine does not read, refused before anything is written; a role another principal declared
//! amended by the owner; a role held to what the settings say, not to its `rule`, a lease among
//! it, and its principals as a set; and what the machine failed with refusing the charter at its
//! role.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::seats::declare::Declaration;
use kernel::shape::ledger::Time;
use kernel::shape::seats::{Breaks, Eligible, Lease};
use munus_machine::Admission;
use munus_machine::speak::{Admits, Change, Changed, Charted, Said};
use wire::{Act, Text};

use crate::space::{World, answered, declare, made, name, principal, register};

/// A role of a charter: as its settings say it, and its `rule`.
type Charting = (Said, Act);

/// The role `role` as a charter says it, any principal eligible, no lease, its seats its keys
/// where `scope` is `key`, matched as `matching` says; with its `rule`, which says the same.
fn role(role: &str, scope: Option<&str>, matching: &str) -> Charting {
    let said = Said {
        role: text(role),
        keys: scope == Some("key"),
        matching: text(matching),
        eligible: Admits::Any,
    };
    let scope = scope.map_or(String::new(), |scope| format!(r#",["scope","{scope}"]"#));
    let pairs = format!(r#"["eligible","any"],["lease","none"],["match","{matching}"]{scope}"#);
    (said, rule(role, &pairs))
}

/// `role`, matched exactly, its seats its keys, eligible to `principals`, named in that order.
fn named(role: &str, principals: &[&str]) -> Charting {
    let said = Said {
        role: text(role),
        keys: true,
        matching: text("exact"),
        eligible: Admits::Principals(principals.iter().map(|principal| text(principal)).collect()),
    };
    let listed = serde_json::to_string(principals).unwrap();
    let pairs =
        format!(r#"["eligible",{listed}],["lease","none"],["match","exact"],["scope","key"]"#);
    (said, rule(role, &pairs))
}

/// `role`, matched exactly, its seats its keys.
fn exact(name: &str) -> Charting {
    role(name, Some("key"), "exact")
}

/// `role`, matched by prefix, its seats its keys.
fn prefix(name: &str) -> Charting {
    role(name, Some("key"), "prefix")
}

/// `role`, matched by prefix, with no scope.
fn unscoped(name: &str) -> Charting {
    role(name, None, "prefix")
}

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

/// What the machine makes of the charter of digest `digit`'s and of `charter`, its roles.
fn charted(world: &World, digit: &str, charter: &[Charting]) -> Charted {
    let (said, rules): (Vec<Said>, Vec<Act>) = charter.iter().cloned().unzip();
    answered(world.machine.chartered(&digest(digit), &said, &rules)).unwrap()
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
    let rules = [exact("agent"), unscoped("runner")];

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

    let charter = charted(&world, "a", &[unscoped("runner")]);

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

    let first = charted(&world, "a", &[exact("agent")]);
    let other = charted(&world, "b", &[prefix("agent")]);
    let again = charted(&world, "a", &[exact("agent")]);
    let last = charted(&world, "a", &[exact("agent")]);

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

    let charter = charted(&world, "a", &[unscoped("runner"), unscoped("agent")]);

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

    let charter = charted(&world, "a", &[exact("agent")]);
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

    let charter = charted(&world, "a", &[exact("agent"), exact("owner")]);

    let refused = Charted::Refused {
        role: text("owner"),
        cause: text("built_in"),
    };
    assert_eq!(charter, refused);
    let agent = changed("agent", Change::Declared, "a", 0);
    assert_eq!(ids(&world), [agent.id.as_str()]);
}

/// A role is held to what the settings say, not to its `rule`: a `rule` that lands and leaves the
/// role otherwise than the settings say refuses the charter at that role.
///
/// Scenario: a space the machine made; the charter of `a`'s digest, whose settings say `runner` is
/// matched by prefix with no scope, while its `rule` says it is matched exactly: a fault between
/// the settings and the `rule`.
///
/// Expected behavior:
/// - the charter is refused at `runner`, its cause that the role does not stand as the charter
///   says once its `rule` was answered;
/// - the `rule` landed: the ledger holds its one entry.
#[test]
fn a_role_is_held_to_what_the_settings_say_and_not_to_its_rule() {
    let world = World::new("charter-held", Vec::new());
    let (said, _) = unscoped("runner");
    let (_, rule) = role("runner", None, "exact");

    let charter = charted(&world, "a", &[(said, rule)]);

    let refused = Charted::Refused {
        role: text("runner"),
        cause: text("the role does not stand as the charter says once its `rule` was answered"),
    };
    assert_eq!(charter, refused);
    assert_eq!(ids(&world).len(), 1);
}

/// A `rule` the machine does not read refuses the charter at its role, naming what is not built,
/// before any `rule` is made.
///
/// Scenario: a space the machine made; the charter of `a`'s digest declaring `agent`, then
/// `runner`, whose `rule` says it is matched by interval, a form the machine does not read from
/// the wire.
///
/// Expected behavior:
/// - the charter is refused at `runner`, its cause beginning `not built: `;
/// - the ledger holds nothing: `agent` was not declared.
#[test]
fn a_rule_the_machine_does_not_read_refuses_the_charter_before_anything_is_written() {
    let world = World::new("charter-unread", Vec::new());
    let (said, _) = unscoped("runner");
    let interval = rule(
        "runner",
        r#"["eligible","any"],["lease","none"],["match","interval"]"#,
    );

    let charter = charted(&world, "a", &[exact("agent"), (said, interval)]);

    let Charted::Refused { role, cause } = charter else {
        panic!("not refused: {charter:?}");
    };
    assert_eq!(role.as_str(), "runner");
    assert!(cause.as_str().starts_with("not built: "), "{cause:?}");
    assert_eq!(ids(&world), Vec::<String>::new());
}

/// An id that another act holds refuses the charter at the role whose `rule` it is, naming the
/// other act, and is never told as the store's failure.
///
/// Scenario: the owner declares `review` under the id `charter:<a's 64 digits>:agent:1`, the one
/// the next start will make `agent`'s `rule` under; then the charter of `a`'s digest declaring
/// `agent`, which reads the space at revision 1.
///
/// Expected behavior:
/// - the owner's act lands;
/// - the charter is refused at `agent`, its cause that another act holds the id, which the
///   machine does not yet answer with the fact the act refers to, `review` none.
#[test]
fn an_id_another_act_holds_refuses_the_charter_at_its_role() {
    let world = World::new("charter-taken", Vec::new());
    let review = Stated::Rule(Rule::Role {
        name: name("review"),
        declaration: Declaration {
            eligible: Some(Eligible::Any),
            ..Declaration::default()
        },
    });
    let id = format!("charter:{}:agent:1", "a".repeat(64));
    let taken = answered(world.machine.admit(
        &principal("owner"),
        &made("owner", None, &id, review),
        b"content",
    ));

    let charter = charted(&world, "a", &[exact("agent")]);

    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
    let Charted::Refused { role, cause } = charter else {
        panic!("not refused: {charter:?}");
    };
    assert_eq!(role.as_str(), "agent");
    assert!(
        cause
            .as_str()
            .starts_with("not built: another act under the id"),
        "{cause:?}"
    );
}

/// A role that stands with a lease does not stand as a charter says, which names none, and no
/// `rule` of the charter takes the lease back, so the charter is refused at that role.
///
/// Scenario: the owner declares `agent`, its seats its keys, any principal eligible, with a lease
/// of 30 seconds broken by presence, made through the machine as the kernel reads it, since the
/// wire reads no lease but `none`; then the charter of `a`'s digest declaring `agent` matched
/// exactly, its seats its keys, any principal eligible, no lease.
///
/// Expected behavior:
/// - the owner's act lands;
/// - the charter is refused at `agent`, its cause that the role does not stand as the charter
///   says once its `rule` was answered.
#[test]
fn a_role_that_stands_with_a_lease_refuses_the_charter() {
    let world = World::new("charter-leased", Vec::new());
    let leased = Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: Declaration {
            keys: Some(true),
            eligible: Some(Eligible::Any),
            lease: Some(Lease {
                silence: Time(30),
                breaks: Breaks::Presence,
            }),
            ..Declaration::default()
        },
    });
    let declared = answered(world.machine.admit(
        &principal("owner"),
        &made("owner", None, "own-1", leased),
        b"content",
    ));

    let charter = charted(&world, "a", &[exact("agent")]);

    assert!(
        matches!(declared, Ok(Admission::Landed { .. })),
        "{declared:?}"
    );
    let refused = Charted::Refused {
        role: text("agent"),
        cause: text("the role does not stand as the charter says once its `rule` was answered"),
    };
    assert_eq!(charter, refused);
}

/// A charter naming principals declares its role for them alone, and finds it standing with the
/// same principals named in any order; one naming fewer amends it.
///
/// Scenario: a space the machine made; the charter of `a`'s digest declaring `agent`, matched
/// exactly, its seats its keys, eligible to `app:b` then `app:a`; `app:c` takes `agent/c`; the
/// charter of `b`'s digest, the same role naming `app:a` then `app:b`; the charter of `c`'s digest
/// naming `app:a` alone; then `app:b` takes `agent/b` (§3.2, `eligible`).
///
/// Expected behavior:
/// - `a`'s declares `agent`, read at 0;
/// - `app:c`'s take is refused `not_eligible`;
/// - `b`'s changes nothing: the same principals in another order are the same set;
/// - `c`'s amends `agent`, read at 1;
/// - `app:b`'s take is then refused `not_eligible`.
#[test]
fn a_charter_naming_principals_stands_with_them_in_any_order() {
    let mut world = World::new("charter-named", Vec::new());

    let first = charted(&world, "a", &[named("agent", &["app:b", "app:a"])]);
    let stranger = world.act("app:c", None, register("c"));
    let again = charted(&world, "b", &[named("agent", &["app:a", "app:b"])]);
    let fewer = charted(&world, "c", &[named("agent", &["app:a"])]);
    let dropped = world.act("app:b", None, register("b"));

    assert_eq!(
        first,
        stood(vec![changed("agent", Change::Declared, "a", 0)], &[])
    );
    assert_eq!(again, stood(Vec::new(), &[]));
    assert_eq!(
        fewer,
        stood(vec![changed("agent", Change::Amended, "c", 1)], &[])
    );
    let codes = [stranger, dropped].map(|came| match came {
        Ok(Admission::Refused { verdict, .. }) => verdict.act.err().map(|refusal| refusal.code),
        other => panic!("not refused by the plane: {other:?}"),
    });
    assert_eq!(
        codes,
        [Some(name("not_eligible")), Some(name("not_eligible"))]
    );
}
