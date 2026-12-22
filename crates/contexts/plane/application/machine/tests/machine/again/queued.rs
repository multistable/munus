// SPDX-License-Identifier: Apache-2.0
//! One write of a space at a time, in one process: each try of a write holds the space's place to
//! write from before its first read until its commit is answered, first come first served, so that
//! no write of the process moves the head under another, and none is decided again for it. A read
//! waits for none; a machine of another space has its own place; and a caller dropped while it
//! waits leaves its place.

use std::collections::BTreeSet;
use std::pin::{Pin, pin};
use std::sync::{Arc, Barrier, Mutex, PoisonError, Weak};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kernel::acts::Stated;
use kernel::project::{Read, Reader, Thing};
use kernel::saying::send::Addressed;
use kernel::shape::ledger::{Id, Name, Space};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use munus_machine::{Admission, BLOCK, Failed, Machine};

use super::seated;
use crate::moving::{Point, Shared};
use crate::space::{Store, World, agent, answered, declare, made, principal, register, send};

/// The machine the tests write through: on the world's store and anchor, its store's calls
/// counted and armed.
pub(super) type Served = Machine<Store, Shared>;

/// A write that has begun and waits, polled by the test.
pub(super) type Waiting = Begun<Result<Admission, Failed>>;

/// A call through a machine that has begun and is polled by the test.
pub(super) type Begun<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Where a write begun inside another is kept until the test polls it again.
pub(super) type Kept = Arc<Mutex<Option<Waiting>>>;

/// `who`'s send under `id` of `content` to `agent/<to>`, through `machine`, begun and not yet
/// polled.
pub(super) fn sending(
    machine: Arc<Served>,
    (who, to): (&str, &str),
    id: &str,
    content: &str,
) -> Waiting {
    let sent = made(who, Some(agent(who)), id, send(agent(to), content));
    let acting = principal(who);
    Box::pin(async move { machine.admit(&acting, &sent, b"content").await })
}

/// Polls `waiting` once, as its caller does when woken, and returns its answer where it gave one.
pub(super) fn polled<T>(waiting: &mut Begun<T>) -> Option<T> {
    match waiting
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

/// What a landed send opened, by its receipt; none where it did not land.
pub(super) fn opened(sent: &Result<Admission, Failed>) -> Option<Referred> {
    match sent {
        Ok(Admission::Landed { verdict, .. }) => {
            (verdict.receipt.as_ref()).map(|receipt| receipt.refers.clone())
        }
        Ok(_) | Err(_) => None,
    }
}

/// The task `task-<n>`, as a receipt refers to it.
pub(super) fn task(n: u64) -> Referred {
    Referred::One(Id(format!("task-{n}")))
}

/// Another machine of the world's space, on its store and anchor and with its lines, shared, so
/// that a write armed inside one of its own can be begun.
pub(super) fn shared(world: &World) -> (Arc<Served>, Weak<Served>) {
    let machine = Arc::new(world.serving(&crate::space::space().0.0));
    let weak = Arc::downgrade(&machine);
    (machine, weak)
}

/// Begins `bo`'s send of `content` under `id` to `agent/ana` through `machine` before the first
/// read its next conversation makes, polls it once there, and keeps it in `kept` where it waits.
fn arm_bo_s_send(machine: &Served, weak: Weak<Served>, (id, content): (&str, &str), kept: &Kept) {
    let (id, content, kept) = (id.to_owned(), content.to_owned(), Arc::clone(kept));
    machine.store().arm(Point::Read(0), move || {
        if let Some(machine) = weak.upgrade() {
            let mut his = sending(machine, ("bo", "ana"), &id, &content);
            let at_once = polled(&mut his);
            assert!(
                at_once.is_none(),
                "a write began inside another: {at_once:?}"
            );
            *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(his);
        }
    });
}

/// Takes the write `kept` holds and polls it once.
pub(super) fn taken(kept: &Kept) -> Option<Result<Admission, Failed>> {
    let waiting = kept.lock().unwrap_or_else(PoisonError::into_inner).take();
    waiting.and_then(|mut waiting| polled(&mut waiting))
}

/// A write that comes in while another is being written waits for it, then lands next, on its
/// first try.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it; as `ana` sends `status?` to `agent/bo` through it, `bo`'s send of
/// `hello` to `agent/ana` through the same machine begins before her conversation's first read.
///
/// Expected behavior:
/// - `bo`'s send gives no answer while hers is written;
/// - hers lands and opens `task-1`; then his lands and opens `task-2`;
/// - the machine read the store's time twice: each send was decided once.
#[test]
fn a_write_that_comes_in_during_another_waits_for_it_and_lands_next_at_its_first_try() {
    let world = seated("queued");
    let (machine, weak) = shared(&world);
    let kept = Kept::default();
    arm_bo_s_send(&machine, weak, ("bo's send", "hello"), &kept);
    let before = machine.store().times();

    let hers = answered(sending(
        Arc::clone(&machine),
        ("ana", "bo"),
        "ana's",
        "status?",
    ));
    let his = taken(&kept);

    assert_eq!(opened(&hers), Some(task(1)));
    assert_eq!(his.as_ref().and_then(opened), Some(task(2)));
    assert_eq!(machine.store().times() - before, 2);
}

/// A caller dropped while it waits for the write before it holds nothing: the next in line goes
/// on, and the dropped write lands nothing.
///
/// Scenario: as in the test above, but `bo`'s send of `hello`, begun inside `ana`'s, is dropped
/// while it waits, and his send of `again` is begun there after it and kept.
///
/// Expected behavior:
/// - hers opens `task-1`;
/// - his kept send lands and opens `task-2`: nothing of the dropped one landed between.
#[test]
fn a_caller_dropped_while_it_waits_holds_nothing_and_the_next_goes_on() {
    let world = seated("dropped");
    let (machine, weak) = shared(&world);
    let kept = Kept::default();
    let inner = Kept::clone(&kept);
    machine.store().arm(Point::Read(0), move || {
        if let Some(machine) = weak.upgrade() {
            let mut dropped = sending(Arc::clone(&machine), ("bo", "ana"), "bo's", "hello");
            assert!(polled(&mut dropped).is_none());
            drop(dropped);
            let mut again = sending(machine, ("bo", "ana"), "bo's again", "again");
            assert!(polled(&mut again).is_none());
            *inner.lock().unwrap_or_else(PoisonError::into_inner) = Some(again);
        }
    });

    let hers = answered(sending(
        Arc::clone(&machine),
        ("ana", "bo"),
        "ana's",
        "status?",
    ));
    let his = taken(&kept);

    assert_eq!(opened(&hers), Some(task(1)));
    assert_eq!(his.as_ref().and_then(opened), Some(task(2)));
}

/// How many seats the large act is sent to, and how many small sends come in after it.
const SEATS: u64 = 12;
const SMALL: u64 = 3;

/// The writes waiting for the one being written take the place in the order they asked for it: a
/// large act that asked first lands next, at its first try, and the small sends that asked after it
/// wait for it, however they are polled.
///
/// Scenario: the space where the owner declared `agent`, and `bo`, `ana` and twelve others took a
/// seat, served by a machine started on it; as `ana` sends `status?` to `agent/bo` through it,
/// before her conversation's first read, `bo` sends a message to a selection of the twelve through
/// the same machine, then `ana` three short messages to `agent/bo`; once hers has landed, the short
/// ones are polled first.
///
/// Expected behavior:
/// - hers opens `task-1`;
/// - polled before it, no short send answers while `bo`'s waits;
/// - `bo`'s lands, opening twelve tasks; then the short ones land, opening `task-14` to `task-16`;
/// - the machine read the store's time five times: each send was decided once.
#[test]
fn a_large_act_that_asked_first_lands_before_the_small_ones_that_asked_after_it() {
    let mut world = seated("first come");
    let others: Vec<_> = (0..SEATS).map(|n| format!("n{n}")).collect();
    for other in &others {
        let came = world.act(other, None, register(other));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    }
    let (machine, weak) = shared(&world);
    let line: Arc<Mutex<Vec<Waiting>>> = Arc::default();
    let inner = Arc::clone(&line);
    machine.store().arm(Point::Read(0), move || {
        if let Some(machine) = weak.upgrade() {
            let mut large = send(agent("bo"), "all of you");
            if let Stated::Send(sent) = &mut large {
                sent.to = Addressed::Selection(others.iter().map(|other| agent(other)).collect());
            }
            let large = made("bo", Some(agent("bo")), "bo's", large);
            let (acting, first) = (principal("bo"), Arc::clone(&machine));
            let large: Waiting =
                Box::pin(async move { first.admit(&acting, &large, b"content").await });
            let small = (0..SMALL).map(|n| {
                let id = format!("s{n}");
                sending(Arc::clone(&machine), ("ana", "bo"), &id, &id)
            });
            let mut asked: Vec<Waiting> = [large].into_iter().chain(small).collect();
            assert!(asked.iter_mut().all(|waiting| polled(waiting).is_none()));
            *inner.lock().unwrap_or_else(PoisonError::into_inner) = asked;
        }
    });
    let before = machine.store().times();

    let hers = answered(sending(
        Arc::clone(&machine),
        ("ana", "bo"),
        "ana's",
        "status?",
    ));
    let mut asked = std::mem::take(&mut *line.lock().unwrap_or_else(PoisonError::into_inner));
    let early: Vec<_> = asked[1..].iter_mut().map(polled).collect();
    let large = polled(&mut asked[0]);
    let small: Vec<_> = asked[1..].iter_mut().filter_map(polled).collect();

    assert_eq!(opened(&hers), Some(task(1)));
    assert!(early.iter().all(Option::is_none), "{early:?}");
    assert!(
        matches!(large, Some(Ok(Admission::Landed { .. }))),
        "{large:?}"
    );
    let tasks: Vec<_> = small.iter().filter_map(opened).collect();
    let after = (SEATS + 2..SEATS + 2 + SMALL).map(task).collect::<Vec<_>>();
    assert_eq!(tasks, after);
    assert_eq!(
        machine.store().times() - before,
        2 + usize::try_from(SMALL).unwrap_or_default()
    );
}

/// A read answers while a write is being written: it waits for none.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it; as `ana` sends `status?` to `agent/bo` through it, `bo` reads his seat
/// through the same machine just before her commit.
///
/// Expected behavior:
/// - the read answers at its first poll, while her send is written;
/// - her send lands.
#[test]
fn a_read_answers_while_a_write_is_written() {
    let world = seated("read beside");
    let (machine, weak) = shared(&world);
    let read = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&read);
    machine.store().arm(Point::Commit, move || {
        if let Some(machine) = weak.upgrade() {
            let seat = Read {
                reader: Reader {
                    credential: Credential("bo".to_owned()),
                    seat: agent("bo"),
                    capacity: None,
                },
                of: Thing::Seat(agent("bo")),
            };
            let polled = pin!(machine.read(&principal("bo"), &seat))
                .poll(&mut Context::from_waker(Waker::noop()));
            *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(polled.is_ready());
        }
    });

    let hers = answered(sending(
        Arc::clone(&machine),
        ("ana", "bo"),
        "ana's",
        "status?",
    ));

    assert_eq!(
        *read.lock().unwrap_or_else(PoisonError::into_inner),
        Some(true)
    );
    assert!(matches!(hers, Ok(Admission::Landed { .. })), "{hers:?}");
}

/// A write in another space does not wait for this space's: each machine has its own place to
/// write.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it, and a machine of the space `other` on the same store and anchor; as
/// `ana` sends `status?` to `agent/bo`, the owner declares `agent` in `other` just before her
/// commit.
///
/// Expected behavior:
/// - the declaration in `other` lands at its first poll, while her send is written;
/// - her send lands.
#[test]
fn a_write_in_another_space_does_not_wait_for_this_space_s() {
    let world = seated("two spaces");
    let (machine, _) = shared(&world);
    let other = world.serving("other");
    let landed = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&landed);
    machine.store().arm(Point::Commit, move || {
        let mut declared = made("owner", None, "owner's", declare());
        declared.space = Space(Name("other".to_owned()));
        let polled = pin!(other.admit(&principal("owner"), &declared, b"content"))
            .poll(&mut Context::from_waker(Waker::noop()));
        let landed = matches!(polled, Poll::Ready(Ok(Admission::Landed { .. })));
        *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(landed);
    });

    let hers = answered(sending(
        Arc::clone(&machine),
        ("ana", "bo"),
        "ana's",
        "status?",
    ));

    assert_eq!(
        *landed.lock().unwrap_or_else(PoisonError::into_inner),
        Some(true)
    );
    assert!(matches!(hers, Ok(Admission::Landed { .. })), "{hers:?}");
}

/// Two landings of one machine that would pass a mark together pass it one after the other: the
/// anchor is advanced once, and no id is skipped.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it; `ana` sends `agent/bo` a block of messages through it, which opens
/// `task-1` to `task-64`; then, as she sends one more, `bo`'s send of `hello` to `agent/ana`
/// through the same machine begins before her conversation's first read.
///
/// Expected behavior:
/// - her last send opens `task-65`, and his `task-66`;
/// - the anchor was advanced twice over all the sends: at the first, and once past the block.
#[test]
fn two_landings_that_pass_a_mark_together_advance_the_anchor_once_and_skip_no_id() {
    let world = seated("crossing together");
    let (machine, weak) = shared(&world);
    let before = world.anchor().advances();
    for n in 1..=BLOCK {
        let sent = answered(sending(
            Arc::clone(&machine),
            ("ana", "bo"),
            &format!("a{n}"),
            &format!("m{n}"),
        ));
        assert_eq!(opened(&sent), Some(task(n)));
    }
    let kept = Kept::default();
    arm_bo_s_send(&machine, weak, ("bo's send", "hello"), &kept);

    let hers = answered(sending(
        Arc::clone(&machine),
        ("ana", "bo"),
        "ana's last",
        "last",
    ));
    let his = taken(&kept);

    assert_eq!(opened(&hers), Some(task(BLOCK + 1)));
    assert_eq!(his.as_ref().and_then(opened), Some(task(BLOCK + 2)));
    assert_eq!(world.anchor().advances() - before, 2);
}

/// Wakes the thread that waits on a future.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// The value of `future`, polled on this thread, which waits between polls until woken.
fn waited<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => thread::park(),
        }
    }
}

/// How many senders act at once, and how many sends each makes.
const SENDERS: usize = 12;
const EACH: usize = 4;

/// Twelve senders acting at once on one machine each land every send, and none is decided again.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it; on twelve threads let go together, each sends `agent/bo` four messages
/// as `ana` through the machine, each saying a text and under an id of its own.
///
/// Expected behavior:
/// - every send lands, and each opens a task of its own: 48 tasks;
/// - the machine read the store's time 48 times: no send was decided twice.
#[test]
fn twelve_senders_at_once_on_one_machine_land_every_send_and_decide_none_again() {
    let world = seated("twelve at once");
    let (machine, _) = shared(&world);
    let together = Arc::new(Barrier::new(SENDERS));
    let before = machine.store().times();

    let threads: Vec<_> = (0..SENDERS)
        .map(|one| {
            let (machine, together) = (Arc::clone(&machine), Arc::clone(&together));
            thread::spawn(move || {
                together.wait();
                (0..EACH)
                    .map(|each| {
                        let id = format!("s{one}-{each}");
                        waited(sending(Arc::clone(&machine), ("ana", "bo"), &id, &id))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let sent: Vec<_> = (threads.into_iter())
        .flat_map(|thread| thread.join().unwrap_or_default())
        .collect();

    let tasks: BTreeSet<_> = sent.iter().filter_map(opened).collect();
    assert_eq!((sent.len(), tasks.len()), (SENDERS * EACH, SENDERS * EACH));
    assert_eq!(machine.store().times() - before, SENDERS * EACH);
}
