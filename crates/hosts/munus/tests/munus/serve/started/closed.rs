// SPDX-License-Identifier: Apache-2.0
//! When a space is closed to a start at a new role, through the built program: at each start whose
//! settings declare a role, whoever owns the space and whoever declared that role first; and, where
//! they declare none, while today's owner is the principal that declared one of the roles that
//! stand. A role an agent's start declared stays that agent's while the settings declare it.

use std::path::{Path, PathBuf};

use client::{Class, Failure};
use wire::{Open, Reason, Receipt};

use super::super::missing;
use super::super::running::{Running, act, dev};

/// The settings' roles: `agent`, its seats its keys, open to any principal.
const AGENT: &str =
    r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;

/// The settings' roles: none.
const NONE: &str = "[]";

/// Starts `munus serve` on the data directory `data`, the space owned by `owner`, its settings
/// declaring `roles`.
fn started(data: &Path, owner: &str, roles: &str) -> Running {
    let words = [
        "--port",
        "0",
        "--data",
        data.to_str().unwrap(),
        "--owner",
        owner,
    ];
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Running::start_with(&folder, &words, &[("MUNUS_CHARTER_ROLES", roles)])
}

/// What an act came to: the reason it was refused with, none where it landed.
type Came = Option<Open<Reason>>;

/// What `answered` came to.
fn came(answered: Result<Receipt, Failure>) -> Came {
    match answered.map_err(|failure| failure.class().clone()) {
        Ok(_) => None,
        Err(Class::Refused(problem)) => Some(problem.refusal().reason().clone()),
        Err(other) => panic!("neither landed nor refused: {other:?}"),
    }
}

/// What a landed act comes to.
const LANDED: Came = None;

/// What an act refused with `reason` comes to.
fn refused(reason: Reason) -> Came {
    Some(Open::Known(reason))
}

/// What `who`'s start at `<role>/<who>` comes to: a take of the seat in its own name.
fn start(running: &Running, who: &str, role: &str) -> Came {
    let line = format!(
        r#"{{"id":"start-{role}-{who}","act":"take","as":{{"seat":"{role}/{who}"}},"declared":["{role}/{who}"]}}"#
    );
    came(running.client(who).act(&dev(), &act(&line)))
}

/// What `who`'s `rule` of `role`, open to any principal, comes to under the id `id`, made as `made`.
fn rule(running: &Running, (who, made): (&str, &str), role: &str, id: &str) -> Came {
    let line = format!(
        r#"{{"id":"{id}","act":"rule","as":{made},"declared":["{role}",["eligible","any"],["scope","key"]]}}"#
    );
    came(running.client(who).act(&dev(), &act(&line)))
}

/// A space whose settings declare a role stays closed when its `owner` changes, at each start.
///
/// Scenario: a start owned by `alice` whose settings declare `agent`; two more on the same store
/// owned by `bob`, the settings the same; at each, a principal new to the space starts at a role
/// that does not stand.
///
/// Expected behavior:
/// - each of the three starts is refused `undeclared`.
#[test]
fn a_space_whose_settings_declare_a_role_stays_closed_when_its_owner_changes() {
    let data = missing("munus-closed-owner");

    let came = [("alice", "cy"), ("bob", "di"), ("bob", "ed")].map(|(owner, who)| {
        let mut running = started(&data, owner, AGENT);
        let came = start(&running, who, "coder");
        running.signalled("TERM");
        came
    });

    assert_eq!(came, [(); 3].map(|()| refused(Reason::Undeclared)));
}

/// A space where an agent's start declared a role is closed from the first start whose settings
/// declare that role, and the role stays its declarer's: a `rule` of it is refused its declarer and
/// the owner `chartered`, since the settings are its one writer, and another agent `no_power`; once
/// the settings leave it out, the space is open again and the declarer's own `rule` lands.
///
/// Scenario: a start with no role in its settings, where ana starts at `agent` and bo at `coder`; a
/// second on the same store whose settings declare `agent`, where cy starts at a new role, at
/// `agent`, and `agent` is ruled by ana from its seat, by bo from its own and by the owner; a third
/// with no role in its settings, where ana rules `agent` again and di starts at a new role.
///
/// Expected behavior:
/// - ana's start and bo's land;
/// - at the second, cy is refused `undeclared` at the new role and admitted at `agent`; the three
///   `rule`s are refused `chartered`, `no_power` and `chartered`;
/// - at the third, ana's `rule` and di's start land.
#[test]
fn an_agent_s_role_that_the_settings_declare_closes_the_space_and_stays_the_agent_s() {
    let data = missing("munus-closed-agent");
    let ana = ("ana", r#"{"seat":"agent/ana"}"#);
    let bo = ("bo", r#"{"seat":"coder/bo"}"#);

    let mut first = started(&data, "owner", NONE);
    let own = [start(&first, "ana", "agent"), start(&first, "bo", "coder")];
    first.signalled("TERM");
    let mut second = started(&data, "owner", AGENT);
    let starts = [
        start(&second, "cy", "tester"),
        start(&second, "cy", "agent"),
    ];
    let ruled = [
        rule(&second, ana, "agent", "a1"),
        rule(&second, bo, "agent", "b1"),
        rule(&second, ("owner", r#""owner""#), "agent", "o1"),
    ];
    second.signalled("TERM");
    let third = started(&data, "owner", NONE);
    let after = [
        rule(&third, ana, "agent", "a2"),
        start(&third, "di", "writer"),
    ];

    assert_eq!(own, [LANDED, LANDED]);
    assert_eq!(starts, [refused(Reason::Undeclared), LANDED]);
    assert_eq!(
        ruled,
        [Reason::Chartered, Reason::NoPower, Reason::Chartered].map(refused)
    );
    assert_eq!(after, [LANDED, LANDED]);
}

/// With no role in the settings a space is closed only while today's owner declared one of its
/// roles: a role the settings declared as the owner keeps it closed once they leave it out, and
/// another owner's name opens it.
///
/// Scenario: a start owned by `alice` whose settings declare `agent`; then, with no role in the
/// settings, one owned by `alice` and one owned by `bob`; at each, a principal new to the space
/// starts at a new role.
///
/// Expected behavior:
/// - the first two starts are refused `undeclared`, and the third lands.
#[test]
fn with_no_role_in_the_settings_another_owner_s_name_opens_the_space() {
    let data = missing("munus-closed-left");
    let cases = [
        ("alice", AGENT, "cy"),
        ("alice", NONE, "di"),
        ("bob", NONE, "ed"),
    ];

    let came = cases.map(|(owner, roles, who)| {
        let mut running = started(&data, owner, roles);
        let came = start(&running, who, "coder");
        running.signalled("TERM");
        came
    });

    let closed = refused(Reason::Undeclared);
    assert_eq!(came, [closed.clone(), closed, LANDED]);
}

/// A new owner's `rule` of a role that stands closes nothing, and its `rule` of a role that does
/// not stand closes the space.
///
/// Scenario: with no role in the settings, a start owned by `alice`, which rules `agent`; then one
/// owned by `bob`, which makes the same `rule` of `agent`, and cy starts at a new role; `bob` rules
/// `desk`, which does not stand, and di starts at a new role.
///
/// Expected behavior:
/// - the three `rule`s land;
/// - cy's start lands, and di's is refused `undeclared`.
#[test]
fn a_new_owner_closes_the_space_by_a_role_that_did_not_stand_alone() {
    let data = missing("munus-closed-again");
    let owner = r#""owner""#;

    let mut first = started(&data, "alice", NONE);
    let alice = rule(&first, ("alice", owner), "agent", "o1");
    first.signalled("TERM");
    let second = started(&data, "bob", NONE);
    let again = rule(&second, ("bob", owner), "agent", "o2");
    let open = start(&second, "cy", "coder");
    let new = rule(&second, ("bob", owner), "desk", "o3");
    let closed = start(&second, "di", "tester");

    assert_eq!([alice, again, new], [LANDED, LANDED, LANDED]);
    assert_eq!((open, closed), (LANDED, refused(Reason::Undeclared)));
}

/// A principal that declared a role of its own and is later named the space's owner closes the
/// space by that role.
///
/// Scenario: with no role in the settings, a start owned by `alice`, where bob starts at `coder` and
/// cy at `tester`; then one owned by `bob`, where di starts at a new role.
///
/// Expected behavior:
/// - bob's start and cy's land, and di's is refused `undeclared`.
#[test]
fn a_principal_named_owner_closes_the_space_by_the_role_it_declared() {
    let data = missing("munus-closed-named");

    let mut first = started(&data, "alice", NONE);
    let own = [start(&first, "bob", "coder"), start(&first, "cy", "tester")];
    first.signalled("TERM");
    let second = started(&data, "bob", NONE);
    let closed = start(&second, "di", "writer");

    assert_eq!(own, [LANDED, LANDED]);
    assert_eq!(closed, refused(Reason::Undeclared));
}

/// Of two servers on one store, the one whose settings declare a role refuses a start at a new
/// role, and the one whose settings declare none admits it, where an agent declared the role: the
/// settings close the space at their own server alone.
///
/// Scenario: a start with no role in its settings, where ana starts at `agent`; beside it, on the
/// same store, one whose settings declare `agent`; cy starts at a new role at the second, and di at
/// the first.
///
/// Expected behavior:
/// - ana's start lands;
/// - cy's is refused `undeclared`, and di's lands.
#[test]
fn a_second_server_without_the_settings_roles_is_open_on_the_same_store() {
    let data = missing("munus-closed-beside");

    let without = started(&data, "owner", NONE);
    let own = start(&without, "ana", "agent");
    let with = started(&data, "owner", AGENT);
    let closed = start(&with, "cy", "coder");
    let open = start(&without, "di", "tester");

    assert_eq!(own, LANDED);
    assert_eq!((closed, open), (refused(Reason::Undeclared), LANDED));
}
