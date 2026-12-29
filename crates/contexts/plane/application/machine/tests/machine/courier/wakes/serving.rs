// SPDX-License-Identifier: Apache-2.0
//! The registration a wake is decided and called by, through the machine (§3.1, §3.4; §8.4, rule
//! 7): the card is the receiver's, the card of the registration that serves the address, a prefix
//! that covers it included; several principals there are a pool, whose wake is not built and is
//! held at every call; and the wake is called only at the door of the registration that serves its
//! address at the call, where that registration's own card says it may be woken.

use kernel::acts::rule::Rule;
use kernel::acts::{Releasing, Stated};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::Decision;
use kernel::shape::seats::{Places, Waking};
use munus_machine::{Admission, Failed, Pass};

use super::{asked, calls, carded, carded_as, opened, waking};
use crate::courier::doors::{at, declared, register as by_prefix, registered};
use crate::space::{World, send};

/// The card a wake is decided by is the receiver's, the card of the registration that serves the
/// address: a registration by prefix gives its card at its own point and at every seat its prefix
/// covers.
///
/// Scenario: the role `agent` matched by prefix; the runtime registered at `agent/run` with a card
/// saying what runs at its door is woken when asked; ana sends `agent/run` a task asking for a
/// wake, then `agent/run/k0` (§2; §3.4; §8.4, rule 7: "where the card says that the receiver may
/// be woken").
///
/// Expected behavior:
/// - the wake asked at `agent/run` is granted;
/// - the one asked at `agent/run/k0` is granted too.
#[test]
fn a_prefix_registration_s_card_counts_at_every_seat_it_serves() {
    let mut world = World::new("wakes-prefix", waking());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);

    let own = asked(&mut world, at("run"), "own point").1;
    let under = asked(&mut world, at("run/k0"), "under it").1;

    assert_eq!(own, Some(Decision::Granted));
    assert_eq!(under, Some(Decision::Granted));
}

/// A card by prefix that says arrivals wake what runs at its door, and so that it may be woken,
/// makes a send that asks for nothing owe a wake at a key its prefix covers.
///
/// Scenario: the role `agent` matched by prefix; the runtime registered at `agent/run` with a card
/// saying arrivals wake what runs at its door; ana sends `agent/run/k0` a task asking for no wake
/// (§8.4, rule 7: "or where the receiver's card declares that arrivals wake it").
///
/// Expected behavior:
/// - the send's receipt says a wake was granted.
#[test]
fn a_prefix_card_saying_arrivals_wake_owes_a_wake_at_a_key_it_covers() {
    let mut world = World::new("wakes-prefix-arrivals", waking());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded_as(&world, "runtime", &run, Waking::OnArrival);

    let landed = world.act("ana", Some(at("ana")), send(at("run/k0"), "arrives"));

    let wake = match landed {
        Ok(Admission::Landed { verdict, .. }) => verdict.receipt.and_then(|got| got.wake),
        other => panic!("the send did not land: {other:?}"),
    };
    assert_eq!(wake, Some(Decision::Granted));
}

/// The owner's declaration of the role `agent`, matched by prefix, of two places, so that two
/// registrations may cover one seat, for `term` where it states one.
pub(super) fn shared(term: Option<Time>) -> Stated {
    let Stated::Rule(Rule::Role { name, declaration }) = declared() else {
        panic!("a role's declaration");
    };
    let places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let declaration = Declaration {
        places,
        term,
        ..declaration
    };
    Stated::Rule(Rule::Role { name, declaration })
}

/// The registrations of two principals that serve one address are a pool, whatever their cards
/// say: a wake owed there is not built, and no door is called.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying arrivals wake what runs at its door, and opens no door; another principal
/// registers `agent/run/k0`, gives no card, and opens its door; ana sends `agent/run/k0` a task
/// asking no wake, and the courier passes at 0 (§3.4: "several runtimes run at one address, which
/// is a pool"; §8.4, rule 7).
///
/// Expected behavior:
/// - the send stops as not built, a wake at a pool;
/// - the pass at 0 calls no wake and rings no door.
#[test]
fn a_pool_of_two_principals_with_one_card_owes_no_wake_and_calls_no_door() {
    let mut world = World::new("wakes-pool-one-card", waking());
    world.act("owner", None, shared(None)).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded_as(&world, "runtime", &run, Waking::OnArrival);
    let key = registered(world.act("other", None, by_prefix("run/k0")));
    opened(&world, "other", &key);

    let came = world.act("ana", Some(at("ana")), send(at("run/k0"), "to a pool"));
    world.at(0);
    let pass = world.react().unwrap();

    let pool = "a wake owed at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert!(
        matches!(&came, Err(Failed::NotBuilt(what)) if what == pool),
        "{came:?}"
    );
    assert!(pass.calls().is_empty(), "{:?}", pass.calls());
    assert!(pass.bells().is_empty(), "{:?}", pass.bells());
}

/// A wake granted while one principal served its address is held as a pool's once a registration
/// of another principal serves it too, and called at no door: which principal's card decided it is
/// no longer one.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door; ana asks a wake at `agent/run/k0`;
/// another principal then registers `agent/run/k0`, giving no card and opening no door; the
/// courier passes at 0 (§3.4: "several runtimes run at one address, which is a pool"; §8.4, rule
/// 7).
///
/// Expected behavior:
/// - the wake is granted;
/// - the pass at 0 calls nothing, and holds the task as a pool's.
#[test]
fn a_wake_whose_address_a_second_principal_comes_to_serve_is_held_as_a_pool_s() {
    let mut world = World::new("wakes-pool-later", waking());
    world.act("owner", None, shared(None)).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, decision) = asked(&mut world, at("run/k0"), "wake me");
    registered(world.act("other", None, by_prefix("run/k0")));

    world.at(0);
    let pass = world.react().unwrap();

    let held: Vec<(Id, &str)> = (pass.held().iter())
        .map(|held| (held.fact.clone(), held.words))
        .collect();
    let pool = "a wake called at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert_eq!(decision, Some(Decision::Granted));
    assert!(pass.calls().is_empty(), "{:?}", pass.calls());
    assert_eq!(held, [(task, pool)]);
}

/// A wake called once is held as a pool's at its next call once a registration of a second
/// principal serves its address: the hold applies to every call, not the first alone.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door, a wait of 30 seconds; ana asks a
/// wake at `agent/run/k0`, and the courier passes at 0, no door answering; another principal then
/// registers `agent/run/k0`, giving no card and opening no door; the courier passes at 90, when the
/// wake is due again (§3.4; §8.4, rules 7 and 9).
///
/// Expected behavior:
/// - call 1 is recorded at 0;
/// - the pass at 90 calls nothing, and holds the task as a pool's.
#[test]
fn a_wake_called_once_is_held_as_a_pool_s_at_its_next_call_once_a_second_principal_serves() {
    let mut world = World::new("wakes-pool-again", waking());
    world.act("owner", None, shared(None)).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, _) = asked(&mut world, at("run/k0"), "wake me");
    let first = calls(&world, &[0]);
    registered(world.act("other", None, by_prefix("run/k0")));

    world.at(90);
    let again = world.react().unwrap();

    let held: Vec<(Id, &str)> = (again.held().iter())
        .map(|held| (held.fact.clone(), held.words))
        .collect();
    let pool = "a wake called at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert_eq!(first, [Some(1)]);
    assert!(again.calls().is_empty(), "{:?}", again.calls());
    assert_eq!(held, [(task, pool)]);
}

/// A wake held as a pool's is called once the second principal's registration has ended: the hold
/// lasts as long as what made it, and a registration of a prefix ends at its release.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door; ana asks a wake at `agent/run/k0`;
/// another principal registers `agent/run/k0`, and the courier passes at 0; that principal releases
/// its registration at 5, and the courier passes (§3.3, rule 4; §3.4; §8.4, rule 7).
///
/// Expected behavior:
/// - the pass at 0 holds the task, and calls nothing;
/// - the release lands;
/// - the pass at 5 holds nothing, and records call 1.
#[test]
fn a_wake_held_as_a_pool_s_is_called_once_the_second_registration_is_released() {
    let mut world = World::new("wakes-pool-ended", waking());
    world.act("owner", None, shared(None)).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, _) = asked(&mut world, at("run/k0"), "wake me");
    let key = registered(world.act("other", None, by_prefix("run/k0")));
    world.at(0);
    let pool = world.react().unwrap();

    world.at(5);
    let release = Stated::Release(Releasing::Hold(Release { hold: key }));
    let released = world.act("other", Some(at("run/k0")), release);
    let then = calls(&world, &[5]);
    let after = world.react().unwrap();

    let held: Vec<&Id> = pool.held().iter().map(|held| &held.fact).collect();
    assert_eq!(held, [&task]);
    assert!(pool.calls().is_empty(), "{:?}", pool.calls());
    assert!(
        matches!(released, Ok(Admission::Landed { .. })),
        "{released:?}"
    );
    assert_eq!(then, [Some(1)]);
    assert!(after.held().is_empty(), "{:?}", after.held());
}

/// A wake is called at the door of the registration that serves its address at the call only where
/// that registration's own card says it may be woken: where one whose card says it may not be
/// woken comes to serve the address after the grant, the wake is held, and its door is not called.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door; ana asks a wake at `agent/run/k0`,
/// which `agent/run` serves; the runtime then registers `agent/run/k0`, its card saying it may not
/// be woken, and opens that door, which now serves the address; the courier passes at 0 (§3.1;
/// §8.4, rule 7: "and then only where the card says that the receiver may be woken").
///
/// Expected behavior:
/// - the wake is granted;
/// - the pass at 0 calls nothing, and holds the task: the card at the door that serves its address
///   says it may not be woken.
#[test]
fn a_wake_is_never_called_at_a_door_whose_own_card_says_it_may_not_be_woken() {
    let mut world = World::new("wakes-not-at-the-call", waking());
    world.act("owner", None, shared(None)).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, decision) = asked(&mut world, at("run/k0"), "wake me");
    let key = registered(world.act("runtime", None, by_prefix("run/k0")));
    carded_as(&world, "runtime", &key, Waking::Not);
    opened(&world, "runtime", &key);

    world.at(0);
    let pass = world.react().unwrap();

    let held: Vec<(Id, &str)> = (pass.held().iter())
        .map(|held| (held.fact.clone(), held.words))
        .collect();
    let unwakeable = "a wake called at a door whose registration's card says what runs there may \
                      not be woken (§8.4, rule 7)";
    assert_eq!(decision, Some(Decision::Granted));
    assert!(pass.calls().is_empty(), "{:?}", pass.calls());
    assert!(held.contains(&(task, unwakeable)), "{held:?}");
}

/// The words of a wake held because its serving registration opens no door where another does.
const ELSEWHERE: &str = "a wake called at an address whose serving registration opens no door, \
                         where another registration that covers it opens one (§3.1; §8.4, rule 7)";

/// A wake is called only at the door of the registration whose card it was decided by, the one
/// that serves its address: where that one opens no door and another registration over the
/// address does, the wake is held as not built and never called at the other's door, and it is
/// called once its own door opens.
///
/// Scenario: the role `agent` matched by prefix, of two places; in two worlds the runtime
/// registers `agent/run`, then `agent/run/k0`. In one, `agent/run`'s card says it is woken when
/// asked and `agent/run/k0`'s that it may not be woken, and ana asks a wake at `agent/run/k0/x`,
/// which `agent/run`, begun first, serves; in the other, the cards the other way round, ana asks a
/// wake at `agent/run/k0`, which it serves. In each, only the door of the registration that does
/// not serve the address is open; the courier passes at 0; the serving registration's door opens at
/// 10, and the courier passes (§3.1; §3.4: "the door of the principal"; §8.4, rule 7).
///
/// Expected behavior:
/// - in each, the wake is granted; the pass at 0 calls nothing and holds the task, its serving
///   registration opening no door where another does;
/// - the pass at 10 calls it once, at the serving registration's door.
#[test]
fn a_wake_is_called_only_at_the_door_of_the_registration_whose_card_decided_it() {
    let made = [("run/k0/x", true), ("run/k0", false)].map(|(to, nested)| {
        let mut world = World::new(&format!("wakes-elsewhere-{nested}"), waking());
        world.act("owner", None, shared(None)).unwrap();
        world.act("ana", None, by_prefix("ana")).unwrap();
        let (wide, narrow) = if nested {
            (Waking::WhenAsked, Waking::Not)
        } else {
            (Waking::Not, Waking::WhenAsked)
        };
        let run = registered(world.act("runtime", None, by_prefix("run")));
        carded_as(&world, "runtime", &run, wide);
        let key = registered(world.act("runtime", None, by_prefix("run/k0")));
        carded_as(&world, "runtime", &key, narrow);
        let (serving, elsewhere) = if nested { (run, key) } else { (key, run) };
        opened(&world, "runtime", &elsewhere);
        let (task, decision) = asked(&mut world, at(to), "wake me");
        let named = |id: &Id| match id {
            id if *id == serving => "serving",
            id if *id == task => "the task",
            _ => "another",
        };

        world.at(0);
        let first = world.react().unwrap();
        world.at(10);
        opened(&world, "runtime", &serving);
        let then = world.react().unwrap();

        let doors = |pass: &Pass| -> Vec<&str> {
            (pass.calls().iter())
                .map(|call| named(&call.door.registration))
                .collect()
        };
        let held: Vec<(&str, &str)> = (first.held().iter())
            .map(|held| (named(&held.fact), held.words))
            .collect();
        (decision, doors(&first), held, doors(&then))
    });

    let one = (
        Some(Decision::Granted),
        Vec::new(),
        vec![("the task", ELSEWHERE)],
        vec!["serving"],
    );
    assert_eq!(made, [one.clone(), one]);
}
