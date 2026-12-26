// SPDX-License-Identifier: Apache-2.0
//! The one refusal the machine takes from its host's settings, `chartered`: a `rule` of a role the
//! settings declare, which the plane would admit, refused before anything is written or counted,
//! for each such role and whoever may make it, the owner or the role's declarer as its seat; after
//! a retry under its id is answered as it was recorded, and after the plane's own refusals; and
//! never a `rule` of another role, or one the host's own charter makes. And what else the settings'
//! roles do: while there is one, a register declares no role.

use kernel::acts::rule::Rule;
use kernel::acts::{Stated, Taking};
use kernel::seats::declare::Declaration;
use kernel::seats::take::Take;
use kernel::shape::ledger::Name;
use kernel::shape::seats::{Eligible, Seat};
use munus_machine::speak::{Admits, Charted, Said};
use munus_machine::{Admission, Failed, Machine};
use wire::{Act, Text};

use crate::moving::Shared;
use crate::space::{Store, World, agent, answered, made, name, principal, register};

/// The `rule` of `role`, any principal eligible.
fn ruled(role: &str) -> Stated {
    Stated::Rule(Rule::Role {
        name: name(role),
        declaration: Declaration {
            eligible: Some(Eligible::Any),
            ..Declaration::default()
        },
    })
}

/// A machine on `world`'s store that refuses `chartered` each `rule` of `agent` and `runner`.
fn chartering(world: &World) -> Machine<Store, Shared> {
    world
        .restarted()
        .chartering(vec![name("agent"), name("runner")])
}

/// What `machine` answers `who`'s act `stated`, made as `seat`, under the id `id`.
fn admitted(
    machine: &Machine<Store, Shared>,
    who: &str,
    seat: Option<Seat>,
    (id, stated): (&str, Stated),
) -> Result<Admission, Failed> {
    answered(machine.admit(&principal(who), &made(who, seat, id, stated), b"content"))
}

/// The role refused `chartered` in `came`, where it is so refused.
fn chartered(came: &Result<Admission, Failed>) -> Option<&Name> {
    match came {
        Ok(Admission::Chartered { role }) => Some(role),
        Ok(
            Admission::Landed { .. }
            | Admission::Retried { .. }
            | Admission::Refused { .. }
            | Admission::LimitChartered { .. },
        )
        | Err(_) => None,
    }
}

/// A `rule` of each role the settings declare is refused `chartered`, whoever may make it, the
/// owner or the role's declarer as its own seat, and writes nothing; a `rule` of another role
/// lands.
///
/// Scenario: ana's first take of `agent/ana` declares `agent`, ana its declarer; then, through a
/// machine whose settings declare `agent` and `runner`: the owner's `rule` of `agent`, the owner's
/// `rule` of `runner`, ana's `rule` of `agent` made as `agent/ana`, and the owner's `rule` of
/// `review`.
///
/// Expected behavior:
/// - the first three are refused `chartered`, naming `agent`, `runner` and `agent`;
/// - the fourth lands;
/// - the ledger holds ana's take and the `rule` of `review` alone.
#[test]
fn a_rule_of_each_chartered_role_is_refused_whoever_may_make_it() {
    let mut world = World::new("chartered-each", Vec::new());
    let taken = world.act("ana", None, register("ana"));
    let machine = chartering(&world);

    let came = [
        admitted(&machine, "owner", None, ("o1", ruled("agent"))),
        admitted(&machine, "owner", None, ("o2", ruled("runner"))),
        admitted(&machine, "ana", Some(agent("ana")), ("a1", ruled("agent"))),
    ];
    let review = admitted(&machine, "owner", None, ("o3", ruled("review")));

    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
    assert_eq!(
        came.each_ref().map(chartered),
        [
            Some(&name("agent")),
            Some(&name("runner")),
            Some(&name("agent"))
        ]
    );
    assert!(matches!(review, Ok(Admission::Landed { .. })), "{review:?}");
    let ids: Vec<String> = (world.ledger().iter())
        .map(|entry| entry.id.0.clone())
        .collect();
    assert_eq!(ids, ["act-1", "o3"]);
}

/// A retry under its id of a `rule` recorded before the settings declared its role is answered
/// as it was recorded; a `rule` of that role under another id is refused.
///
/// Scenario: the owner's `rule` of `agent`, `own-1`, lands through a machine with no charter; then,
/// through a machine whose settings declare `agent`, the same act under `own-1`, and the owner's
/// `rule` of `agent` under `own-2` (§9, clause 3: the id "decides before anything else").
///
/// Expected behavior:
/// - the retry is answered as recorded, a retry;
/// - the act under `own-2` is refused `chartered`.
#[test]
fn a_retry_of_a_rule_recorded_before_the_charter_is_answered_as_it_was() {
    let world = World::new("chartered-retry", Vec::new());
    let first = answered(world.machine.admit(
        &principal("owner"),
        &made("owner", None, "own-1", ruled("agent")),
        b"content",
    ));
    let machine = chartering(&world);

    let again = admitted(&machine, "owner", None, ("own-1", ruled("agent")));
    let anew = admitted(&machine, "owner", None, ("own-2", ruled("agent")));

    assert!(matches!(first, Ok(Admission::Landed { .. })), "{first:?}");
    assert!(matches!(again, Ok(Admission::Retried { .. })), "{again:?}");
    assert_eq!(chartered(&anew), Some(&name("agent")));
}

/// The plane's refusal of a `rule` comes before `chartered`: a principal with no power over a
/// chartered role is told the plane's refusal, as for any role, and learns nothing of the charter.
///
/// Scenario: through a machine whose settings declare `agent`, `mallory`'s `rule` of `agent` made
/// as `agent/mallory`, a seat it does not attend, and her `rule` of `review` made so.
///
/// Expected behavior:
/// - each is refused by the plane `not_holder`.
#[test]
fn a_stranger_s_rule_of_a_chartered_role_is_refused_by_the_plane() {
    let world = World::new("chartered-stranger", Vec::new());
    let machine = chartering(&world);
    let at = Some(agent("mallory"));

    let came = [("m1", "agent"), ("m2", "review")]
        .map(|(id, role)| admitted(&machine, "mallory", at.clone(), (id, ruled(role))));

    let codes = came.map(|came| match came {
        Ok(Admission::Refused { verdict, .. }) => verdict.act.err().map(|refusal| refusal.code),
        other => panic!("not refused by the plane: {other:?}"),
    });
    assert_eq!(codes, [Some(name("not_holder")), Some(name("not_holder"))]);
}

/// A register at a role that does not stand is refused `undeclared` through a machine whose
/// settings declare a role, whoever declared it first, and declares its role through one whose
/// settings declare none.
///
/// Scenario: ana's first take of `agent/ana` declares `agent`, ana its declarer; then bo's take of
/// `desk/bo`, through a machine whose settings declare `agent` and `runner`, and under another id
/// through one, on the same store, whose settings declare no role.
///
/// Expected behavior:
/// - the first is refused by the plane `undeclared`;
/// - the second lands.
#[test]
fn a_register_declares_no_role_where_the_settings_declare_one() {
    let mut world = World::new("chartered-closed", Vec::new());
    let taken = world.act("ana", None, register("ana"));
    let seat = Seat {
        role: name("desk"),
        ..agent("bo")
    };
    let desk = Stated::Take(Taking::Seat(Take {
        seat,
        incarnation: None,
    }));

    let closed = admitted(&chartering(&world), "bo", None, ("b1", desk.clone()));
    let open = admitted(&world.restarted(), "bo", None, ("b2", desk));

    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
    let Ok(Admission::Refused { verdict, .. }) = closed else {
        panic!("not refused by the plane: {closed:?}");
    };
    let code = verdict.act.err().map(|refusal| refusal.code);
    assert_eq!(code, Some(name("undeclared")));
    assert!(matches!(open, Ok(Admission::Landed { .. })), "{open:?}");
}

/// The host's own charter makes its roles stand through the machine that refuses their `rule`s
/// from anyone else.
///
/// Scenario: a machine whose settings declare `agent` and `runner` applies the charter of `a`'s
/// digest declaring `agent`, matched exactly, its seats its keys, any principal eligible.
///
/// Expected behavior:
/// - the charter stands, `agent` declared.
#[test]
fn the_host_s_own_charter_is_not_refused() {
    let world = World::new("chartered-own", Vec::new());
    let machine = chartering(&world);
    let said = Said {
        role: Text::new("agent").unwrap(),
        keys: true,
        matching: Text::new("exact").unwrap(),
        eligible: Admits::Any,
    };
    let line = r#"{"id":"charter","act":"rule","as":"owner","declared":["agent",["eligible","any"],["lease","none"],["match","exact"],["scope","key"]]}"#;
    let rule: Act = serde_json::from_str(line).unwrap();

    let came = answered(machine.chartered(&format!("sha256:{}", "a".repeat(64)), &[said], &[rule]));

    assert!(
        matches!(&came, Ok(Charted::Stood { changed, .. }) if changed.len() == 1),
        "{came:?}"
    );
}
