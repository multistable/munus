// SPDX-License-Identifier: Apache-2.0
//! Which register declares its role (§3.2): by who declared the roles that stand, whose register it
//! is and who owns the space.

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, kind};
use munus_kernel::shape::ledger::{Fact, Id};
use munus_kernel::shape::parties::Chain;
use munus_kernel::shape::seats::{Hold, Region, Role};

use crate::talk::{
    agent, at, converse, kinds, made, name, principal, refusal, registration, scope, seat, world,
};

/// `who`'s register at `<role>/<who>`, a role that does not stand.
fn register(who: &str, role: &str) -> Made {
    made(
        who,
        None,
        "t1",
        Stated::Take(Taking::Seat(Take {
            seat: seat(role, who),
            incarnation: None,
        })),
    )
}

/// A world for `who`'s register at a new `role`, in a space that `owner` owns, which holds one role
/// for each of `declarers`, declared by it.
fn standing(who: &str, role: &str, owner: &str, declarers: &[&str]) -> Answers {
    let own = seat(role, who);
    let mut world = world(&[who], "t1", std::slice::from_ref(&own));
    world.put::<kind::Role>(name(role), None);
    let stand = (0..declarers.len()).map(|nth| name(&format!("role-{nth}")));
    world.put::<kind::Roles>((), stand.collect());
    world.put::<kind::Declarers>((), declarers.iter().map(|by| principal(by)).collect());
    world.put::<kind::Owner>(scope(), Some(principal(owner)));
    world.put::<kind::Overlapping>(Region::Seat(own.clone()), Vec::new());
    world.put::<kind::Begun>(Region::Seat(own), 0);
    world.put::<kind::Revoked>((principal(who), scope()), false);
    world.put::<kind::Revision>((), at(1));
    world.put::<kind::Made>((name("hold"), 1), Id("hold-1".to_owned()));
    world
}

/// The code `who`'s register at a new `role` is refused, or the declarer of the role it declares.
fn answered(who: &str, role: &str, owner: &str, declarers: &[&str]) -> Result<String, String> {
    let world = standing(who, role, owner, declarers);
    let verdict = converse::<Admit>(&register(who, role), &world).0.unwrap();
    match (verdict.act, verdict.facts.first()) {
        (Err(refusal), _) => Err(refusal.code.0),
        (Ok(_), Some(Fact::Role(role))) => Ok(role.declarer.0.0.clone()),
        (Ok(_), first) => panic!("a register that declares no role: {first:?}"),
    }
}

/// A register at a role that does not stand declares it while neither the space's owner nor its own
/// principal has declared a role, whoever else has.
///
/// Scenario: a table of a register at `coder`, which does not stand. What varies is whose register
/// it is, who owns the space, and who declared each role that stands (§3.2).
///
/// Expected behavior:
/// - it lands, its principal the role's declarer, where no role stands and where others, neither the
///   owner nor it, declared those that do, the owner's own register among them;
/// - it is refused `undeclared` where the owner declared one, or it did, whatever others declared;
/// - the owner is the principal the space names, whatever its name: a principal that owns the space
///   no more is one of the others.
#[test]
fn a_register_declares_its_role_while_neither_the_owner_nor_its_principal_has_declared_one() {
    let cases: [(&str, &str, &[&str], bool); 11] = [
        ("bo", "owner", &[], true),
        ("bo", "owner", &["ana"], true),
        ("bo", "owner", &["ana", "cy", "ana"], true),
        ("bo", "owner", &["owner"], false),
        ("bo", "owner", &["ana", "owner"], false),
        ("bo", "owner", &["bo"], false),
        ("bo", "owner", &["ana", "bo"], false),
        ("owner", "owner", &["ana"], true),
        ("owner", "owner", &["ana", "owner"], false),
        ("bo", "alice", &["alice"], false),
        ("bo", "alice", &["owner"], true),
    ];

    for (who, owner, declarers, declares) in cases {
        let expected = if declares {
            Ok(who.to_owned())
        } else {
            Err("undeclared".to_owned())
        };
        assert_eq!(
            answered(who, "coder", owner, declarers),
            expected,
            "{who} in {owner}'s space, roles by {declarers:?}"
        );
    }
}

/// A register that would declare a role named as the scope's built-in role is refused `built_in`,
/// and one that would declare none is refused `undeclared` first.
///
/// Scenario: bo registers at `owner/bo` where no role stands; where ana declared one; where the
/// space's owner did; and where bo did (§3.2, §6.1).
///
/// Expected behavior:
/// - the first two are refused `built_in`;
/// - the last two are refused `undeclared`.
#[test]
fn a_register_at_the_built_in_role_is_refused_built_in_where_it_would_declare_it() {
    let met = [&[][..], &["ana"], &["owner"], &["bo"]]
        .map(|declarers| answered("bo", "owner", "owner", declarers).unwrap_err());

    assert_eq!(met, ["built_in", "built_in", "undeclared", "undeclared"]);
}

/// A register at a role that does not stand asks who declared the roles, and their names only where
/// it declares none.
///
/// Scenario: bo registers at `coder/bo` where ana declared the one role that stands, and where the
/// space's owner did (§3.2; §8.1, step 4).
///
/// Expected behavior:
/// - both ask, in the round after the role, who owns the space and who declared each role;
/// - the first then asks for no role's name, and the second for every one, to say the nearest.
#[test]
fn a_register_asks_the_roles_names_only_where_it_declares_none() {
    let [declares, missed] = ["ana", "owner"].map(|by| {
        let world = standing("bo", "coder", "owner", &[by]);
        kinds(&converse::<Admit>(&register("bo", "coder"), &world).1)
    });

    assert_eq!(declares[3], "Owner Declarers");
    assert_eq!(missed[3..], ["Owner Declarers", "Roles"]);
    assert!(!declares.contains(&"Roles".to_owned()), "{declares:?}");
}

/// A take made as a seat is no register: it declares no role, where its principal's register would.
///
/// Scenario: ana declared `planner`, the one role that stands, and it admits cy, who attends
/// `planner/cy` and has declared none. cy takes `lock/cy`, a seat of a role that does not stand, as
/// `planner/cy`; and registers there, a take made as no seat (§3.2; §8.1, step 4).
///
/// Expected behavior:
/// - the take made as `planner/cy` is refused `undeclared`, with no fact;
/// - the register lands, and declares `lock`.
#[test]
fn a_take_made_as_a_seat_declares_no_role_where_its_principal_s_register_would() {
    let own = seat("planner", "cy");
    let mut world = standing("cy", "lock", "owner", &["ana"]);
    let live = registration("cy", &own, 1);
    world.put::<kind::Role>(
        name("planner"),
        Some(Role {
            name: name("planner"),
            declarer: principal("ana"),
            ..agent()
        }),
    );
    world.put::<kind::Entry>(
        (principal("cy"), Some(own.clone()), Id("t1".to_owned())),
        None,
    );
    world.put::<kind::Holders>(own.clone(), vec![Hold::Live(live.clone())]);
    world.put::<kind::Chain>(
        (principal("cy"), own.clone(), None),
        Some(Chain {
            registration: live,
            binding: None,
        }),
    );
    let register = register("cy", "lock");
    let as_a_seat = Made {
        seat: Some(own),
        ..register.clone()
    };

    let refused = converse::<Admit>(&as_a_seat, &world).0.unwrap();
    let landed = converse::<Admit>(&register, &world).0.unwrap();

    assert_eq!(refusal(&refused), Some(("undeclared", None)));
    assert!(refused.facts.is_empty(), "{:?}", refused.facts);
    assert!(
        matches!(landed.facts.first(), Some(Fact::Role(role)) if role.name == name("lock")),
        "{landed:?}"
    );
}
