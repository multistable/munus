// SPDX-License-Identifier: Apache-2.0
//! Work under a hold (§3.2): an admitted send in the capacity of a binding is work under it, which
//! its verdict keeps whatever the binding's role states of a lease, and which starts the silence of
//! a lease that work breaks again; a refused send keeps none, and a send that comes at the instant
//! the silence runs out comes after the binding's end.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Releasing, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::kind;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Entry, Fact, Id, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::{Author, Capacity, Credential};
use munus_kernel::shape::seats::{Breaks, Ending, Hold, Lapse, Lease, Role, Worked};

use crate::bind::team;
use crate::parties::{lending, send_in};
use crate::saying::world::{Came, World};
use crate::talk::{converse, declaration, live_hold, name, principal, registration, seat, space};

/// A send in the capacity of a binding is work under it, whatever its binding's role states of a
/// lease, and its verdict keeps when it came and when the binding next falls due with it.
///
/// Scenario: ana, attending `agent/ana`, sends `x` to bo at 0 in the capacity of `hold-7`, the live
/// binding of `team/x` that `agent/ana` holds, taken at 0, where `team` states a lease of 100 that
/// work breaks; no lease; and a lease of no silence that presence breaks, ana's registration
/// attending the seat (§3.2, work under a hold; §8.1, step 4). What varies is `team`'s lease.
///
/// Expected behavior:
/// - under each, its entry is admitted, by ana as `agent/ana` in the capacity of `hold-7`;
/// - under the lease that work breaks, it keeps work under `hold-7` at 0, next due at 100;
/// - under no lease it keeps work at 0 with no due time, and under the lease that presence breaks
///   work at 0, next due at 0.
#[test]
fn a_send_in_the_capacity_of_a_binding_is_work_under_it_whatever_its_lease() {
    let hold_7 = Capacity::Hold(Id("hold-7".to_owned()));
    let decided = |lease: Option<Lease>| {
        let mut world = lending();
        let role = Role {
            lease,
            keepalive: false,
            ..team(1)
        };
        world.put::<kind::Role>(name("team"), Some(role));
        world.put::<kind::Holders>(
            seat("agent", "ana"),
            vec![Hold::Live(registration("ana", &seat("agent", "ana"), 2))],
        );
        converse::<Admit>(&send_in(hold_7.clone()), &world)
            .0
            .unwrap()
    };
    let lease = |silence: u64, breaks: Breaks| {
        Some(Lease {
            silence: Time(silence),
            breaks,
        })
    };
    let worked = |due: Option<u64>| {
        Some(Worked {
            hold: Id("hold-7".to_owned()),
            at: Time(0),
            due: due.map(Time),
        })
    };

    for (verdict, due) in [
        (decided(lease(100, Breaks::Work)), Some(100)),
        (decided(None), None),
        (decided(lease(0, Breaks::Presence)), Some(0)),
    ] {
        assert_eq!(
            verdict.act.as_ref().map(|entry| entry.author.clone()),
            Ok(Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: Some(hold_7.clone()),
                chain: Vec::new(),
            })
        );
        assert_eq!(verdict.worked, worked(due));
    }
}

/// A send in the capacity of a binding whose lease work breaks names the last work under the
/// binding in one round with its last heartbeat, before any check asks for either.
///
/// Scenario: ana, attending `agent/ana`, sends `x` to bo in the capacity of `hold-7`, the live
/// binding of `team/x` that `agent/ana` holds, where `team` states a lease of 100 that work breaks
/// and that a heartbeat keeps alive; the binding's role is known once its chain is (§3.2; §8.1,
/// step 4).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   `Measure`, `Holders`, `Revision`, `Made` and `Made`, then `OpenTurn`, `Role` and `Door`, then
///   `Signal` and `Worked`.
#[test]
fn a_send_names_the_last_work_under_its_capacity_with_its_last_heartbeat() {
    let mut world = lending();
    let role = Role {
        lease: Some(Lease {
            silence: Time(100),
            breaks: Breaks::Work,
        }),
        keepalive: true,
        ..team(1)
    };
    world.put::<kind::Role>(name("team"), Some(role));
    world.put::<kind::Signal>(
        (
            munus_kernel::shape::ledger::Signal::Heartbeat,
            Id("hold-7".to_owned()),
        ),
        None,
    );

    let (_, rounds) = converse::<Admit>(&send_in(Capacity::Hold(Id("hold-7".to_owned()))), &world);

    assert_eq!(
        crate::talk::kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Holders Revision Made Made",
            "OpenTurn Role Door Card Keyed",
            "Signal Worked"
        ]
    );
}

/// Returns a world where `team` states a lease of 100 that work breaks and no heartbeat keeps
/// alive, ana and bo register their own agent's seats, and ana binds `team/x` as `agent/ana` at
/// 1260; with the id of her binding.
fn bound() -> (World, Id) {
    let mut world = World::default();
    let mut leased = declaration();
    leased.keys = Some(false);
    leased.lease = Some(Lease {
        silence: Time(100),
        breaks: Breaks::Work,
    });
    leased.keepalive = Some(false);
    for (role, declared) in [("agent", declaration()), ("team", leased)] {
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role {
                name: name(role),
                declaration: declared,
            }),
        );
    }
    let take = |at: &str, point: &str| {
        Stated::Take(Taking::Seat(Take {
            seat: seat(at, point),
            incarnation: None,
        }))
    };
    world.must("ana", None, take("agent", "ana"));
    world.must("bo", None, take("agent", "bo"));
    world.now = Time(1260);
    let taken = world.must("ana", Some(seat("agent", "ana")), take("team", "x"));
    let binding = taken.facts.iter().find_map(live_hold).unwrap();
    (world, binding)
}

/// Returns what ana's send of `content` to `agent/bo` as `agent/ana`, in the capacity of `team/x`,
/// at `at`, came to.
fn send(world: &mut World, content: &str, at: u64) -> Came {
    world.now = Time(at);
    world.acts += 1;
    let made = Made {
        credential: Credential("ana".to_owned()),
        space: space(),
        seat: Some(seat("agent", "ana")),
        capacity: Some(Capacity::Seat(seat("team", "x"))),
        under: None,
        id: Id(format!("act-{}", world.acts)),
        digest: Digest(format!("act-{}'s", world.acts)),
        stated: Stated::Send(Send {
            to: Addressed::Seat(seat("agent", "bo")),
            content: Digest(content.to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        }),
    };
    world.decided(&made)
}

/// Returns the work that an admitted act's verdict keeps, and none for a refused act or a check not
/// built.
fn kept(came: &Came) -> Option<Worked> {
    match came {
        Ok(Ok(verdict)) => verdict.worked.clone(),
        Ok(Err(_)) | Err(_) => None,
    }
}

/// An entry as these tests read it: its act, what it states bare, its outcome, its time and its
/// effects.
type Recorded = (Act, Vec<Said>, Outcome, Time, Vec<Effect>);

/// Returns what the space's entries record after its first `before`.
fn recorded(world: &World, before: usize) -> Vec<Recorded> {
    world
        .state
        .entries
        .iter()
        .skip(before)
        .map(|entry: &Entry| {
            (
                entry.act,
                entry.declared.said.clone(),
                entry.outcome,
                entry.time,
                entry.effects.clone(),
            )
        })
        .collect()
}

/// Returns the plane's `end` of `hold` by its lease, due at `due` and recorded at `at`.
fn lapsed(hold: &Id, due: u64, at: u64) -> Recorded {
    (
        Act::Reaction(Reaction::End),
        vec![Said::Name(name("lapsed"))],
        Outcome::Applied { due: Time(due) },
        Time(at),
        vec![Effect::from(hold.clone())],
    )
}

/// Returns how `hold` reads as ended: when, and how.
fn ending(world: &World, hold: &Id) -> Option<(Time, Ending)> {
    match world.state.facts.get(hold) {
        Some(Fact::Hold(Hold::Ended(ended))) => Some((ended.ended, ended.ending.clone())),
        Some(
            Fact::Hold(Hold::Live(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_),
        )
        | None => None,
    }
}

/// A binding's lease counts its silence from the last send in its capacity, so an act that names
/// the binding after the silence from its take has run out finds it live, and its end falls due a
/// silence after that send.
///
/// Scenario: `team` states a lease of 100 that work breaks and no heartbeat keeps alive; ana binds
/// `team/x` as `agent/ana` at 1260 and sends `x` to bo at 1270 in its capacity; then she releases
/// the binding at 1365, and, apart, sends `y` to bo in the same capacity at 1375 (§3.2, work under
/// a hold; §3.3, rule 4; §8.1, step 4). What varies is the act that names the binding, and its
/// time.
///
/// Expected behavior:
/// - the first send is admitted and keeps work under the binding at 1270, next due at 1370;
/// - at 1365 the release is admitted and records its own entry alone, and the binding reads as
///   released at 1365;
/// - at 1375 the send records first the plane's `end` of the binding, `lapsed`, due at 1370, and
///   the binding reads as lapsed by its lease at 1370.
#[test]
fn a_binding_s_lease_counts_its_silence_from_a_send_in_its_capacity() {
    let (mut world, binding) = bound();
    let sent = send(&mut world, "x", 1270);
    let after = |act: &dyn Fn(&mut World)| {
        let mut world = world.clone();
        let before = world.state.entries.len();
        act(&mut world);
        let recorded = recorded(&world, before);
        (recorded, ending(&world, &binding))
    };

    let (in_time, released) = after(&|world| {
        world.now = Time(1365);
        world
            .act(
                "ana",
                Some(seat("agent", "ana")),
                Stated::Release(Releasing::Hold(Release {
                    hold: binding.clone(),
                })),
            )
            .ok();
    });
    let (late, lapsed_at) = after(&|world| {
        send(world, "y", 1375).ok();
    });

    assert_eq!(
        kept(&sent),
        Some(Worked {
            hold: binding.clone(),
            at: Time(1270),
            due: Some(Time(1370)),
        })
    );
    assert_eq!(
        in_time
            .iter()
            .map(|(act, said, ..)| (*act, said.clone()))
            .collect::<Vec<_>>(),
        vec![(Act::Release, vec![Said::Name(name("released"))])]
    );
    assert_eq!(released, Some((Time(1365), Ending::Release)));
    assert_eq!(late.first(), Some(&lapsed(&binding, 1370, 1375)));
    assert_eq!(lapsed_at, Some((Time(1370), Ending::Lapse(Lapse::Lease))));
}

/// Work that comes at the instant a lease's silence runs out comes too late: the binding's end is
/// recorded first, and the send is refused; a second earlier it is in time.
///
/// Scenario: as above, ana binds `team/x` at 1260 and sends `x` to bo at 1270 in its capacity; she
/// then sends `y` in the same capacity at 1370, the instant the silence from the first send runs
/// out, and, apart, at 1369 (§3.2; §5, a fact ends at the first of its ends; §8.1, step 4). What
/// varies is the time of the second send.
///
/// Expected behavior:
/// - at 1370 the plane's `end` of the binding, `lapsed`, due at 1370, is recorded alone; the send
///   is refused `capacity_ended`, and the work kept under the binding still reads 1270;
/// - at 1369 the send is admitted with nothing recorded before its entry, keeps work at 1369, next
///   due at 1469, and the work kept reads 1369.
#[test]
fn work_at_the_instant_a_lease_s_silence_runs_out_comes_too_late() {
    let (mut world, binding) = bound();
    send(&mut world, "x", 1270).ok();
    let again = |at: u64| {
        let mut world = world.clone();
        let before = world.state.entries.len();
        let came = send(&mut world, "y", at);
        let recorded = recorded(&world, before);
        (came, recorded, world.state.worked.get(&binding).copied())
    };

    let (late, at_the_instant, kept_late) = again(1370);
    let (in_time, before_it, kept_in_time) = again(1369);

    assert_eq!(at_the_instant, vec![lapsed(&binding, 1370, 1370)]);
    assert_eq!(
        late.map(|came| came.map(|_| ()).map_err(|refused| refused.code)),
        Ok(Err(name("capacity_ended")))
    );
    assert_eq!(kept_late, Some(Time(1270)));
    assert_eq!(
        before_it.iter().map(|(act, ..)| *act).collect::<Vec<_>>(),
        vec![Act::Send]
    );
    assert_eq!(
        kept(&in_time),
        Some(Worked {
            hold: binding.clone(),
            at: Time(1369),
            due: Some(Time(1469)),
        })
    );
    assert_eq!(kept_in_time, Some(Time(1369)));
}

/// A send in the capacity of a binding that is refused keeps no work under it.
///
/// Scenario: as above, ana binds `team/x` at 1260 and sends `x` to bo at 1270 in its capacity; at
/// 1300 she sends `x` to bo again in the same capacity, while the first is unattended (§3.2, work
/// is an admitted act; §6.7, repeats).
///
/// Expected behavior:
/// - the second send is refused `repeat`;
/// - the work kept under the binding still reads 1270.
#[test]
fn a_refused_send_keeps_no_work() {
    let (mut world, binding) = bound();
    send(&mut world, "x", 1270).ok();

    let repeated = send(&mut world, "x", 1300);

    assert_eq!(
        repeated.map(|came| came.map(|_| ()).map_err(|refused| refused.code)),
        Ok(Err(name("repeat")))
    );
    assert_eq!(world.state.worked.get(&binding), Some(&Time(1270)));
}
