// SPDX-License-Identifier: Apache-2.0
//! A `rule` that declares a role, by the scope's owner (§3.2, §8.1): its rounds, the role it
//! declares, its refusal, and each check it meets that is not built; in `limit`, a `rule` that
//! sets lines of §6.7; and, in `built_in`, the name of the scope's built-in role, which no path
//! declares.

mod built_in;
mod limit;

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Fact, Revision};
use munus_kernel::shape::parties::{Author, Capacity, Chain};
use munus_kernel::shape::seats::{
    Eligible, Ended, Ending, Hold, Holder, Lands, Match, OnFull, Places, Region, Role,
};

use crate::talk::{
    agent, at, converse, declaration, kinds, made, name, principal, refusal, refused_whole,
    registration, scope, seat, world,
};

/// `who`'s rule, under the id `r1`, that declares `agent`, as `seat`.
fn rule(who: &str, as_seat: Option<munus_kernel::shape::seats::Seat>) -> Made {
    made(
        who,
        as_seat,
        "r1",
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: declaration(),
        }),
    )
}

/// A world whose owner is `owner`, where `agent` is declared as `role`, ana attends no seat, and
/// the answers are read at revision 0.
fn ruling(role: Option<Role>) -> Answers {
    let mut world = world(&["owner", "ana"], "r1", &[seat("agent", "ana")]);
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world.put::<kind::Role>(name("agent"), role);
    world.put::<kind::Revision>((), at(0));
    world.put::<kind::Chain>((principal("ana"), seat("agent", "ana"), None), None);
    world
}

/// The world `world`, where ana attends `agent/ana` by her registration of it.
fn attended(mut world: Answers) -> Answers {
    let ana = seat("agent", "ana");
    world.put::<kind::Chain>(
        (principal("ana"), ana.clone(), None),
        Some(Chain {
            registration: registration("ana", &ana, 1),
            binding: None,
        }),
    );
    world.put::<kind::Holders>(ana.clone(), vec![Hold::Live(registration("ana", &ana, 1))]);
    world
}

/// The owner's rule that declares a role is admitted in three rounds, names no fact, and
/// declares the role with its defaults.
///
/// Scenario: the scope's owner, acting with no seat (§1.1), declares `agent`, whose seats are
/// its keys, eligible to any principal, in a world where it is not yet declared and the
/// answers are read at revision 0.
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Owner`, `Role` and `Revision`;
/// - its entry is admitted at revision 1, by the owner with no seat, stating `agent`, and
///   names no fact;
/// - it declares `agent` by the owner: its seats its keys, any principal eligible, one
///   place, a take that lands at once and is refused where no place is free, and no lease,
///   term or delay (§3.2).
#[test]
fn the_owner_s_rule_declares_a_role_with_its_defaults_and_names_no_fact() {
    let (verdict, rounds) = converse::<Admit>(&rule("owner", None), &ruling(None));

    let verdict = verdict.unwrap();
    assert_eq!(
        kinds(&rounds),
        ["Principal", "Entry", "Owner Role Revision"]
    );
    let entry = verdict.act.clone().unwrap();
    assert_eq!(
        (
            entry.revision,
            entry.author,
            entry.declared.said,
            entry.effects
        ),
        (
            Revision(1),
            Author::Owner(principal("owner")),
            vec![Said::Name(name("agent"))],
            Vec::new()
        )
    );
    assert_eq!(
        verdict.facts,
        [Fact::Role(Role {
            matching: Match::Exact,
            keepalive: true,
            name: name("agent"),
            declarer: principal("owner"),
            keys: true,
            eligible: Eligible::Any,
            carries: Vec::new(),
            places: Places {
                lower: 1,
                upper: Some(1),
            },
            on_full: OnFull::Refuse,
            lands: Lands::Take,
            lease: None,
            term: None,
            delay: None,
            cooloff: None,
        })]
    );
}

/// A rule made with no seat by a principal that is not the scope's owner is refused
/// `not_holder`.
///
/// Scenario: ana, who is not the owner, declares `agent` naming no seat (§2).
///
/// Expected behavior:
/// - it is refused `not_holder`, with no rule.
#[test]
fn a_rule_with_no_seat_by_a_principal_not_the_owner_is_refused_not_holder() {
    let (verdict, _) = converse::<Admit>(&rule("ana", None), &ruling(None));

    assert_eq!(refusal(&verdict.unwrap()), Some(("not_holder", None)));
}

/// A rule made as a seat its author does not attend is refused `not_holder`, before anything
/// else is read.
///
/// Scenario: ana declares `agent` as `agent/ana`, a seat she holds no live registration of
/// (§2; §8.1, step 3).
///
/// Expected behavior:
/// - it is refused `not_holder`, with no rule;
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Owner`
///   and `Revision`: the role of the seat it is made as, which what falls due on a registration
///   reads, is the role it declares.
#[test]
fn a_rule_made_as_a_seat_its_author_does_not_attend_is_refused_not_holder() {
    let (verdict, rounds) =
        converse::<Admit>(&rule("ana", Some(seat("agent", "ana"))), &ruling(None));

    assert_eq!(refusal(&verdict.unwrap()), Some(("not_holder", None)));
    assert_eq!(
        kinds(&rounds),
        ["Principal", "Entry", "Chain Role Holders Owner Revision"]
    );
}

/// Each check that a rule meets and that is not built stops it as not built, and never
/// passes it.
///
/// Scenario: the owner's rule that declares `agent`, made in a capacity (§2).
///
/// Expected behavior:
/// - it stops as not built, as an act in a capacity, and gives no verdict.
#[test]
fn each_check_a_rule_meets_and_that_is_not_built_stops_it_and_never_passes_it() {
    let mut in_capacity = rule("owner", None);
    in_capacity.capacity = Some(Capacity::Seat(seat("review", "space")));

    let (decided, _) = converse::<Admit>(&in_capacity, &ruling(None));

    assert_eq!(decided.map(|_| ()), Err(NotBuilt("an act in a capacity")));
}

/// A party declares a role as a seat it attends, and is its declarer.
///
/// Scenario: ana, attending `agent/ana`, declares `desk` as that seat, where it is not yet
/// declared and `agent` is (§2, §3.2).
///
/// Expected behavior:
/// - its entry is admitted, by ana as `agent/ana`, stating `desk`;
/// - it declares `desk` with ana as its declarer.
#[test]
fn a_party_declares_a_role_as_a_seat_it_attends_and_is_its_declarer() {
    let desk = made(
        "ana",
        Some(seat("agent", "ana")),
        "r1",
        Stated::Rule(Rule::Role {
            name: name("desk"),
            declaration: declaration(),
        }),
    );
    let mut world = attended(ruling(Some(agent())));
    world.put::<kind::Role>(name("desk"), None);

    let (verdict, _) = converse::<Admit>(&desk, &world);

    let verdict = verdict.unwrap();
    let entry = verdict.act.unwrap();
    assert_eq!(
        (entry.author, entry.declared.said),
        (
            Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            vec![Said::Name(name("desk"))]
        )
    );
    let [Fact::Role(declared)] = verdict.facts.as_slice() else {
        panic!("no role declared");
    };
    assert_eq!(declared.declarer, principal("ana"));
}

/// A role declared again is amended at once by its declarer or the owner, who states each live
/// hold of the role again beside it, and refused to any other party.
///
/// Scenario: `agent` is declared by the owner with one place, ana's registration of `agent/ana`
/// live and bo's of `agent/bo` released; the owner declares it again with two places; ana,
/// attending `agent/ana`, does the same (§3.2; §3.3, a change to a role revokes nobody; §8.2, a
/// hold falls due by its role as it stands; §12, the power to amend a role).
///
/// Expected behavior:
/// - the owner's is admitted, stating `agent` and `amend`; the role has two places and is
///   otherwise unchanged, and ana's live registration is stated again, unchanged, after it, and
///   bo's ended one is not;
/// - its fourth round asks for every hold of `agent`, and its fifth for ana's as it stood;
/// - ana's is refused `no_power`, with no rule.
#[test]
fn a_role_declared_again_is_amended_by_its_declarer_or_the_owner_and_refused_to_others() {
    let mut two = rule("owner", None);
    two.stated = Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: munus_kernel::seats::declare::Declaration {
            places: Some(Places {
                lower: 1,
                upper: Some(2),
            }),
            ..declaration()
        },
    });
    let mut by_ana = two.clone();
    by_ana.credential = munus_kernel::shape::parties::Credential("ana".to_owned());
    by_ana.seat = Some(seat("agent", "ana"));

    let live = registration("ana", &seat("agent", "ana"), 1);
    let ended = Hold::Ended(Ended {
        id: munus_kernel::shape::ledger::Id("bo's hold".to_owned()),
        holder: Holder::Principal(principal("bo")),
        region: Region::Seat(seat("agent", "bo")),
        units: 1,
        generation: munus_kernel::shape::ledger::Generation(1),
        ended: munus_kernel::shape::ledger::Time(0),
        ending: Ending::Release,
    });
    let holds = |mut world: Answers| {
        let every = Region::All {
            space: crate::talk::space(),
            role: name("agent"),
        };
        world.put::<kind::Overlapping>(every, vec![Hold::Live(live.clone()), ended.clone()]);
        world.put::<kind::Hold>(live.id.clone(), Some(Hold::Live(live.clone())));
        world.put::<kind::Revision>((), at(1));
        world
    };

    let (owner, rounds) = converse::<Admit>(&two, &holds(ruling(Some(agent()))));
    let (ana, _) = converse::<Admit>(&by_ana, &holds(attended(ruling(Some(agent())))));

    let owner = owner.unwrap();
    assert_eq!(
        owner.act.unwrap().declared.said,
        vec![Said::Name(name("agent")), Said::Name(name("amend"))]
    );
    let mut amended = agent();
    amended.places = Places {
        lower: 1,
        upper: Some(2),
    };
    assert_eq!(
        owner.facts,
        [Fact::Role(amended), Fact::Hold(Hold::Live(live))]
    );
    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Owner Role Revision",
            "Overlapping",
            "Hold"
        ]
    );
    assert_eq!(refusal(&ana.unwrap()), Some(("no_power", None)));
}

/// A role is declared again in as many rounds however many registrations of it are live.
///
/// Scenario: `agent` is declared by the owner, and 1, then 40, parties each registered a seat of it;
/// the owner declares it again (§3.2; §8.2, a hold falls due by its role as it stands).
///
/// Expected behavior:
/// - each is admitted, and the rounds are the same, five, each registration as it stood asked for in
///   the last, together.
#[test]
fn a_role_is_declared_again_in_as_many_rounds_however_many_registrations_are_live() {
    let rounds = [1, 40].map(|count| {
        let mut world = ruling(Some(agent()));
        let every = Region::All {
            space: crate::talk::space(),
            role: name("agent"),
        };
        let holds: Vec<Hold> = (0..count)
            .map(|n| format!("w{n}"))
            .map(|who| Hold::Live(registration(&who, &seat("agent", &who), 1)))
            .collect();
        for hold in &holds {
            world.put::<kind::Hold>(crate::talk::held(hold).clone(), Some(hold.clone()));
        }
        world.put::<kind::Overlapping>(every, holds);
        world.put::<kind::Revision>((), at(1));

        let (decided, rounds) = converse::<Admit>(&rule("owner", None), &world);
        assert!(decided.unwrap().act.is_ok(), "{count}");
        rounds.len()
    });

    assert_eq!(rounds, [5, 5]);
}

/// A role declared again with a scope takes the scope it states, and declared again with none
/// keeps its own, as it keeps every other field the declaration leaves out.
///
/// Scenario: `lock` is declared by the owner with no keys, and `agent` with its seats as keys;
/// each is declared again, once with `scope: key`, once with `scope: path`, and once naming no
/// scope (§3.1, a principal holds the seats of a role whose seats are its keys; §3.2; §3.3, a
/// change to a role revokes nobody).
///
/// Expected behavior:
/// - with `scope: key` each role's seats are its keys;
/// - with `scope: path` neither role's seats are;
/// - naming no scope, each keeps what it was, and every other field of each is unchanged.
#[test]
fn a_role_declared_again_takes_the_scope_it_states_and_keeps_its_own_where_it_states_none() {
    use munus_kernel::seats::declare::{Declaration, amended};
    let keyless = Declaration {
        keys: Some(false),
        ..declaration()
    };
    let lock =
        munus_kernel::seats::declare::role(name("lock"), &keyless, principal("owner")).unwrap();
    let only = |keys: Option<bool>| Declaration {
        keys,
        eligible: None,
        ..declaration()
    };
    for role in [lock, agent()] {
        for (stated, keys) in [(Some(true), true), (Some(false), false), (None, role.keys)] {
            let mut want = role.clone();
            want.keys = keys;
            assert_eq!(amended(&role, &only(stated)), Ok(want), "{stated:?}");
        }
    }
}

/// A refused rule's verdict carries nothing of its own.
///
/// Scenario: ana, who is not the owner, declares `agent` naming no seat, which admission
/// refuses, with nothing falling due on its way (§1.1, §2).
///
/// Expected behavior:
/// - the verdict is the refusal `not_holder` whole: no entry, and no fact, budget, measure,
///   head, receipt or signal.
#[test]
fn a_refused_rule_s_verdict_carries_nothing_of_its_own() {
    let (verdict, _) = converse::<Admit>(&rule("ana", None), &ruling(None));

    assert_eq!(verdict, Ok(refused_whole("not_holder", None)));
}
