// SPDX-License-Identifier: Apache-2.0
//! What has an address looked at again where a wake is owed (§8.4, rule 7), through the machine: a card
//! that says yes again, where the plane lost what followed the first; and the end of a registration that
//! a refused act records. Each journey's test names the invariants it holds, in the kit's words.

use kernel::acts::{Releasing, Stated};
use kernel::doors::open::Describe;
use kernel::seats::door::Carding;
use kernel::seats::end::Release;
use kernel::shape::ledger::{Signal, Time};
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Card, Waking};
use munus_machine::Admission;
use store::Beside;
use store_suite::Point as Lost;

use super::super::doors::{at, register as by_prefix, registered};
use super::serving::shared;
use super::{asked, bo_world, calls, carded, carded_as, opened, waking};
use crate::space::{World, agent, answered, principal, register, send, space, take};

/// A card's yes that ends in an error once it is kept is good at the next one: the client says it
/// again, and what is owed under it is looked at.
///
/// Holds `nothing-lost`.
///
/// Scenario: bo is registered, with a card saying what runs at its door is woken when asked, and no
/// door; ana sends bo a task asking for a wake at 0, and bo takes it; the card says no, bo's door opens
/// at 2, and the courier passes; at 5 the card says yes, and the store keeps it but its answer is lost;
/// the courier passes, and the card says yes again at 6 (§8.4, rule 7).
///
/// Expected behavior:
/// - nothing is called at 2, and the first yes ends in an error;
/// - the pass at 6 records call 1.
#[test]
fn a_card_said_again_after_an_error_has_what_is_owed_under_it_called() {
    let (mut world, bo) = bo_world("wakes-card-again");
    let (task, _) = asked(&mut world, agent("bo"), "are you there?");
    world.act("bo", Some(agent("bo")), take(&task.0)).unwrap();
    carded_as(&world, "bo", &bo, Waking::Not);
    world.at(2);
    opened(&world, "bo", &bo);
    let held = calls(&world, &[2]);
    world.at(5);
    let carding = Carding {
        credential: Credential("bo".to_owned()),
        registration: bo.clone(),
        card: Card {
            repeat_safe: false,
            shared_state: false,
            wait: None,
            waking: Waking::WhenAsked,
        },
    };
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let ended = answered(world.machine.signal::<Describe>(&principal("bo"), &carding));
    let lost = calls(&world, &[5]);
    world.at(6);
    carded(&world, "bo", &bo);
    let made = calls(&world, &[6]);

    assert!(ended.is_err(), "{ended:?}");
    assert_eq!((held, lost, made), (vec![None], vec![None], vec![Some(1)]));
}

/// What one pass, one opening or one start looks at is kept in one write, however many addresses it is:
/// where the answer to that write is lost, every one of them was kept.
///
/// Scenario: bo and cy are registered, each with a card saying what runs at its door is woken when asked,
/// and no door; ana sends each a task asking for a wake at 0; the courier's pass at 0 is told to look at
/// both, by a start, and the store takes its next write but loses the answer (§8.4, rule 7).
///
/// Expected behavior:
/// - the pass ends in an error;
/// - both addresses are looked at next a day after their wakes were asked.
#[test]
fn what_one_pass_puts_off_is_kept_in_one_write() {
    let (mut world, _) = bo_world("wakes-one-write");
    let cy = registered(world.act("cy", None, register("cy")));
    carded(&world, "cy", &cy);
    for who in ["bo", "cy"] {
        asked(&mut world, agent(who), who);
    }
    world.at(0);
    answered(world.machine.started()).unwrap();
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let ended = world.react();
    let next: Vec<_> = (["bo", "cy"].into_iter())
        .map(|who| {
            let about = kernel::rules::wakes::key(&agent(who));
            let store = world.store();
            let kept = answered(store.signal(&space(), Signal::Looked, &about)).unwrap();
            kept.and_then(|kept| kept.due)
        })
        .collect();

    assert!(ended.is_err(), "{ended:?}");
    assert_eq!(next, [Some(Time(86_400)); 2]);
}

/// A registration that ends on the way of its own holder's refused act has each address it covered
/// looked at, as one an admitted act ends does.
///
/// Holds `nothing-lost`.
///
/// Scenario: the role `agent` matched by prefix, of two places, for a term of 100; the runtime registers
/// `agent/run`, its card saying it is woken when asked, and opens its door; ana asks a wake at
/// `agent/run/k0`; another principal registers `agent/run/k0` at 2; the runtime releases its registration
/// at 50 and registers again, with its card and its door, and the courier passes; at 102 the other's registration ends at its term,
/// which a send of its own records on the way to its refusal, and the courier passes (§3.3, rule 4; §3.4;
/// §8.1, step 4; §8.4, rule 7).
///
/// Expected behavior:
/// - the pass at 50 holds the wake as a pool's; the send is refused, and records the end;
/// - the pass at 102 records call 1.
#[test]
fn a_registration_that_ends_by_a_refused_act_has_its_addresses_looked_at() {
    let mut world = World::new("wakes-refused-end", waking());
    world.act("owner", None, shared(Some(Time(100)))).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    asked(&mut world, at("run/k0"), "wake me");
    world.at(2);
    registered(world.act("other", None, by_prefix("run/k0")));
    world.at(50);
    let release = Stated::Release(Releasing::Hold(Release { hold: run }));
    world.act("runtime", Some(at("run")), release).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let pool = world.react().unwrap();

    world.at(102);
    let refused = world.act("other", Some(at("run/k0")), send(at("ana"), "am I there?"));
    let made = calls(&world, &[102]);

    assert_eq!(pool.held().len(), 1, "{pool:?}");
    let (ends, code) = match refused {
        Ok(Admission::Refused { verdict, .. }) => {
            let code = verdict.act.err().map(|refusal| refusal.code.0);
            (verdict.due.len(), code)
        }
        other => panic!("the send was not refused: {other:?}"),
    };
    assert_eq!((ends, code.as_deref()), (1, Some("not_holder")));
    assert_eq!(made, [Some(1)]);
}
