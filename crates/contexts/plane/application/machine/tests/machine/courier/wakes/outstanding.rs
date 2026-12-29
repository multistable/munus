// SPDX-License-Identifier: Apache-2.0
//! A call outstanding at an address (§8.4, rule 7): it is until its `ok`, or to the end of the last
//! second at which a reply to it counts, whatever becomes of the registration it was made at; and an
//! `ok` that ends a request is counted once, to one who asked. Walks drawn from a seed hold both over sends, passes, answers in time and
//! late, a door opened again, a registration begun anew or by the next holder, and a card that says no
//! and yes. Each test names the invariants it holds, in the kit's words.

use std::collections::BTreeSet;

use kernel::acts::{Releasing, Stated};
use kernel::doors::open::Open;
use kernel::rules::wakes::counted;
use kernel::seats::door::{Opening, Woke};
use kernel::seats::end::Release;
use kernel::shape::hand::{Call, Carries};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::Decision;
use kernel::shape::parties::Credential;
use kernel::shape::seats::Waking;
use munus_machine::Admission;

use super::super::doors::registered;
use super::{bo_world, carded, carded_as, opened, read};
use crate::space::{World, agent, answered, name, principal, register, send};

/// Who asks for wakes in a walk.
const WHO: [&str; 2] = ["ana", "cy"];

/// The seeds of the walks, in each of which a wake is asked while a call is outstanding, and has to wait
/// for it, and an `ok` comes too late to count.
const SEEDS: [u64; 6] = [1, 3, 5, 6, 7, 8];

/// The steps of a walk.
const STEPS: usize = 80;

/// An `ok` that ended a request or was counted: when it came, and to whom it was counted.
type Ok = (u64, Vec<&'static str>);

/// A walk in a world, drawn from a seed.
struct Walk {
    world: World,
    bo: Id,
    seed: u64,
    now: u64,
    /// Each call made, with when.
    calls: Vec<(u64, Call)>,
    oks: Vec<Ok>,
    /// How many wakes were asked while a call was outstanding, and folded into it.
    waited: usize,
    /// How many `ok`s came after the time by which a reply to their call counts.
    late: usize,
}

impl Walk {
    /// Returns a number from 0 up to, and not including, `bound`.
    fn below(&mut self, bound: u64) -> u64 {
        self.seed = (self.seed)
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) % bound
    }

    /// Returns one of `items`.
    fn one<T: Copy>(&mut self, items: &[T]) -> T {
        let at = self.below(u64::try_from(items.len()).unwrap());
        items[usize::try_from(at).unwrap()]
    }

    /// Makes one step of the walk, the `n`th, and a pass after it.
    fn step(&mut self, n: usize) {
        match self.below(11) {
            0 | 1 => self.asks(n),
            2 | 3 => {
                self.now += self.one(&[1, 7, 29, 31, 300, 3660]);
                self.world.at(self.now);
            }
            4 | 5 => self.answers(1),
            6 => self.answers(u64::MAX),
            7 => {
                let wait = Some(Time(self.one(&[10, 30, 60])));
                let opening = Opening {
                    credential: Credential("bo".to_owned()),
                    registration: self.bo.clone(),
                    address: name("http://127.0.0.1/door"),
                    carries: Carries::Bell,
                    wait,
                    at_once: None,
                };
                answered(
                    self.world
                        .machine
                        .signal::<Open>(&principal("bo"), &opening),
                )
                .unwrap();
            }
            8 => self.bo = registered(self.world.act("bo", None, register("bo"))),
            9 => {
                let hold = self.bo.clone();
                let ended = Stated::Release(Releasing::Hold(Release { hold }));
                self.world.act("bo", Some(agent("bo")), ended).unwrap();
                self.bo = registered(self.world.act("bo", None, register("bo")));
                carded(&self.world, "bo", &self.bo);
                opened(&self.world, "bo", &self.bo);
            }
            _ => {
                let waking = self.one(&[Waking::Not, Waking::WhenAsked]);
                carded_as(&self.world, "bo", &self.bo, waking);
            }
        }
        let pass = self.world.react().unwrap();
        let made = pass.calls().iter().map(|call| (self.now, call.clone()));
        self.calls.extend(made);
    }

    /// Has one of [`WHO`] send bo a task that asks for a wake.
    fn asks(&mut self, n: usize) {
        let who = self.one(&WHO);
        let Stated::Send(mut stated) = send(agent("bo"), &format!("work {n}")) else {
            panic!("a send");
        };
        stated.wake = true;
        let sent = (self.world).act(who, Some(agent(who)), Stated::Send(stated));
        let Ok(Admission::Landed { verdict, .. }) = sent else {
            panic!("the send did not land: {sent:?}");
        };
        let wake = verdict.receipt.and_then(|receipt| receipt.wake);
        self.waited += usize::from(self.outstanding() && wake == Some(Decision::Folded));
    }

    /// Whether the last call made is outstanding: a reply to it counts still, and no `ok` came since.
    fn outstanding(&self) -> bool {
        self.calls.last().is_some_and(|(then, call)| {
            self.now <= call.counts_until.0 && self.oks.iter().all(|(at, _)| at < then)
        })
    }

    /// Has the door of one of the last `among` calls made answer it `ok`.
    fn answers(&mut self, among: u64) {
        let made = u64::try_from(self.calls.len()).unwrap();
        if made == 0 {
            return;
        }
        let at = made - 1 - self.below(made.min(among));
        let call = self.calls[usize::try_from(at).unwrap()].1.clone();
        let before = read(&self.world);
        let woke = Woke {
            door: call.door.registration,
            to: call.key,
            call: call.id,
        };
        let replied = answered(self.world.machine.woke(&woke)).unwrap();
        let to: Vec<&str> = (WHO.into_iter())
            .filter(|who| replied.measures == counted(&agent("bo"), Some(&principal(who))))
            .collect();
        if read(&self.world) != before || !replied.measures.is_empty() {
            assert!(self.now <= call.counts_until.0, "late: {woke:?}");
            self.oks.push((self.now, to));
        } else if self.now > call.counts_until.0 {
            self.late += 1;
        }
    }
}

/// The walk of [`STEPS`] steps drawn from `seed`: bo's door is open and its card says what runs there is
/// woken when asked.
fn walked(seed: u64) -> Walk {
    let (mut world, bo) = bo_world(&format!("wakes-outstanding-{seed}"));
    registered(world.act("cy", None, register("cy")));
    opened(&world, "bo", &bo);
    let mut walk = Walk {
        world,
        bo,
        seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        now: 0,
        calls: Vec::new(),
        oks: Vec::new(),
        waited: 0,
        late: 0,
    };
    for n in 0..STEPS {
        walk.step(n);
    }
    walk
}

/// At one address no call begins while a reply to the one before it still counts, unless an `ok` came
/// between them; and every `ok` that ends a request comes by the time its call counts until, and is counted once, to
/// one who asked.
///
/// Holds `wakes-within-budget`.
///
/// Scenario: six walks of 80 steps, each a send that asks for a wake, a time that passes, an `ok` to
/// the last call or to any made before, a door opened again with another wait, a registration begun
/// anew, one released and begun by the next, or a card that says no or yes; a pass after each.
///
/// Expected behavior:
/// - each call begins after the last second at which a reply to the one before it counts, or an `ok`
///   came since;
/// - each `ok` that ends a request is counted to exactly one of ana and cy;
/// - in each walk a wake is asked while a call is outstanding, and an `ok` comes too late to count;
/// - over the walks both an `ok` that counts, and two calls with none between, come often.
#[test]
fn no_two_calls_are_outstanding_at_one_address_and_each_ok_is_counted_once() {
    let (mut counted, mut again) = (0, 0);
    let mut charged = BTreeSet::new();
    for seed in SEEDS {
        let walk = walked(seed);
        for pair in walk.calls.windows(2) {
            let ((then, first), (now, _)) = (&pair[0], &pair[1]);
            let between = (walk.oks.iter()).any(|(at, _)| then <= at && at <= now);
            assert!(
                *now > first.counts_until.0 || between,
                "walk {seed}: calls at {then} and {now}"
            );
            again += usize::from(!between);
        }
        for (at, to) in &walk.oks {
            assert_eq!(to.len(), 1, "walk {seed}: the `ok` at {at}");
            charged.extend(to.iter().copied());
        }
        assert!(
            walk.waited > 0 && walk.late > 0,
            "walk {seed}: {} asked while a call was outstanding, and {} late",
            walk.waited,
            walk.late
        );
        counted += walk.oks.len();
    }

    assert!(counted > 20 && again > 5, "{counted} and {again}");
    assert_eq!(charged, BTreeSet::from(WHO));
}
