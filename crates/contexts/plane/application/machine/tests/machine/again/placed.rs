// SPDX-License-Identifier: Apache-2.0
//! Where each write takes the space's one place to write: the making of the space before its first
//! read of the anchor, and a courier's pass and a signal before their conversation's first read,
//! as an act does; so that, in one process, none of them is decided at a head another write of the
//! process moves, and none but the holder of the place drops what the machine holds of its anchor.

use std::sync::{Arc, Mutex, PoisonError};

use kernel::acts::Stated;
use kernel::admit::beat::Beat;
use kernel::seats::beat::Heartbeat;
use kernel::shape::ask::Heard;
use kernel::shape::ledger::Time;
use kernel::shape::parties::Credential;
use munus_machine::{Admission, Failed, Pass};

use super::queued::{Begun, Kept, Waiting, polled, shared, taken};
use crate::heartbeat::{kept, registered};
use crate::moving::Point;
use crate::space::{World, agent, answered, declare, lines, made, principal, register, send, take};

/// Where a call begun inside a write is kept until the test polls it again.
type Line<T> = Arc<Mutex<Option<Begun<Result<T, Failed>>>>>;

/// Takes the call `line` keeps and polls it once.
fn next<T>(line: &Line<T>) -> Option<Result<T, Failed>> {
    let waiting = line.lock().unwrap_or_else(PoisonError::into_inner).take();
    waiting.and_then(|mut waiting| polled(&mut waiting))
}

/// An act that comes in while the space is being made waits for the making, which holds the place
/// to write as a write does, and then lands in the space made.
///
/// Scenario: a space whose anchor holds no generation of it, served by a machine started on it; as
/// the machine makes the space, just before it advances the anchor to the space's first generation,
/// the owner declares `agent` through the same machine.
///
/// Expected behavior:
/// - the declaration gives no answer while the space is made;
/// - the space is made; then the declaration lands.
#[test]
fn an_act_that_comes_in_while_the_space_is_made_waits_for_it_and_lands() {
    let world = World::unanchored("made in its place", lines());
    let machine = Arc::new(world.restarted());
    let weak = Arc::downgrade(&machine);
    let kept = Kept::default();
    let inner = Kept::clone(&kept);
    world.anchor().arm(move || {
        if let Some(machine) = weak.upgrade() {
            let declared = made("owner", None, "owner's", declare());
            let acting = principal("owner");
            let mut declaring: Waiting =
                Box::pin(async move { machine.admit(&acting, &declared, b"content").await });
            let at_once = polled(&mut declaring);
            assert!(
                at_once.is_none(),
                "an act began inside the making: {at_once:?}"
            );
            *inner.lock().unwrap_or_else(PoisonError::into_inner) = Some(declaring);
        }
    });

    let making = answered(machine.make());
    let declared = taken(&kept);

    assert!(making.is_ok(), "{making:?}");
    assert!(
        matches!(declared, Some(Ok(Admission::Landed { .. }))),
        "{declared:?}"
    );
}

/// A courier's pass that comes in while an act is being written waits for it before its first
/// read, then lands at its first try, after the act.
///
/// Scenario: `ana` sent `agent/bo` `status?` at 0 with a deadline of 5; at 6, as `cy` takes his
/// agent's seat through a machine on the space, the courier passes over the space through the same
/// machine, begun before the take's first read (§8.2).
///
/// Expected behavior:
/// - the pass gives no answer while the take is written;
/// - the take lands; then the pass lands, and the ledger ends with the take and then the plane's
///   `end` of `task-1`;
/// - the machine read the store's time twice: the pass was decided once.
#[test]
fn a_pass_that_comes_in_during_an_act_waits_for_it_and_lands_next_at_its_first_try() {
    let mut world = World::new("pass in line", lines());
    let mut status = send(agent("bo"), "status?");
    if let Stated::Send(sent) = &mut status {
        sent.deadline = Some(Time(5));
    }
    for (who, seat, stated) in [
        ("owner", None, declare()),
        ("bo", None, register("bo")),
        ("ana", None, register("ana")),
        ("ana", Some(agent("ana")), status),
    ] {
        let came = world.act(who, seat, stated);
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    }
    world.at(6);
    let (machine, weak) = shared(&world);
    let passing = Line::<Pass>::default();
    let inner = Arc::clone(&passing);
    machine.store().arm(Point::Read(0), move || {
        if let Some(machine) = weak.upgrade() {
            let mut pass: Begun<Result<Pass, Failed>> =
                Box::pin(async move { machine.react().await });
            assert!(polled(&mut pass).is_none(), "a pass began inside an act");
            *inner.lock().unwrap_or_else(PoisonError::into_inner) = Some(pass);
        }
    });
    let before = machine.store().times();

    let taking = made("cy", None, "act-cy", register("cy"));
    let took = answered(machine.admit(&principal("cy"), &taking, b"content"));
    let pass = next(&passing);

    assert!(matches!(took, Ok(Admission::Landed { .. })), "{took:?}");
    assert!(matches!(pass, Some(Ok(Pass::Landed { .. }))), "{pass:?}");
    let last: Vec<String> = (world.ledger().iter().rev().take(2))
        .map(|entry| entry.id.0.clone())
        .collect();
    assert_eq!(last, ["end:task-1/expired:1:1", "act-cy"]);
    assert_eq!(machine.store().times() - before, 2);
}

/// A signal that comes in while an act is being written waits for it before its first read, then
/// is kept at its first try, on what the act left.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0, and `ana`
/// sends `status?` to `agent/bo`; at 60, as `bo` takes the task through a machine on the space,
/// work under his registration, `bo` heartbeats through the same machine, begun before the take's
/// first read (§3.2).
///
/// Expected behavior:
/// - the heartbeat gives no answer while the take is written;
/// - the take lands; then the heartbeat is kept at 60, its registration due at 150;
/// - the machine read the store's time twice: the heartbeat was decided once.
#[test]
fn a_signal_that_comes_in_during_an_act_waits_for_it_and_is_kept_next_at_its_first_try() {
    let (mut world, registrations) = registered("signal in line", &["bo", "ana"]);
    let bo = registrations[0].clone();
    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    world.at(60);
    let (machine, weak) = shared(&world);
    let beating = Line::<Heard>::default();
    let (inner, hold) = (Arc::clone(&beating), bo.clone());
    machine.store().arm(Point::Read(0), move || {
        if let Some(machine) = weak.upgrade() {
            let heartbeat = Heartbeat {
                credential: Credential("bo".to_owned()),
                hold,
            };
            let acting = principal("bo");
            let mut beat: Begun<Result<Heard, Failed>> =
                Box::pin(async move { machine.signal::<Beat>(&acting, &heartbeat).await });
            assert!(polled(&mut beat).is_none(), "a signal began inside an act");
            *inner.lock().unwrap_or_else(PoisonError::into_inner) = Some(beat);
        }
    });
    let before = machine.store().times();

    let taking = made("bo", Some(agent("bo")), "act-bo", take("task-1"));
    let took = answered(machine.admit(&principal("bo"), &taking, b"content"));
    let beat = next(&beating);

    assert!(matches!(took, Ok(Admission::Landed { .. })), "{took:?}");
    let heard = beat.map(kept);
    assert_eq!(heard, Some(Some((bo, 60, Some(150)))));
    assert_eq!(machine.store().times() - before, 2);
}
