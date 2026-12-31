// SPDX-License-Identifier: Apache-2.0
//! The kit's second driver, `MachineDriver`, beside the replayer's `KernelDriver`: each vector's
//! space is a machine over a fresh embedded store in memory and an anchor in memory, whose owner
//! and lines are the vector's. A step's act is spelled by the replayer's own `spell` and admitted
//! through the machine; a read is made through the machine and spelled by the replayer's own
//! `observe`. What the machine stops is out of scope, in its own words; what the store refuses is
//! a failure, never a stop ([`stopped`]). These tests are the tool's alone, and the one place
//! the embedded store is taken: the tool has no example and no bench, which Cargo would give it.
//!
//! The driver stops these itself, before the machine is asked, in its own words or the
//! replayer's:
//! - a setting of the vector that the replayer does not build;
//! - a step of any kind but `act`, `time`, `courier`, `door`, `card`, `reply`, `backup` and
//!   `restore`, every signal among them;
//! - a `courier`, a `backup` or a `restore` that states a field beyond `do`, and a restore with
//!   no backup before it (`restore`);
//! - an act that the replayer does not spell or aim;
//! - a `door`, `card` or `reply` step that the replayer does not spell, in the words of its kind
//!   (`door: …`, `card: …`, `reply: …`);
//! - an act with a gate, which the machine does not rule, or one the replayer does not spell;
//! - a `time` whose advance is no whole number of seconds;
//! - a read of a thing that is no `<role>/<point>` or id, or that no party attends to read;
//! - a read of a grant, a measure or a record, which [`Space`] does not take to the machine, in
//!   the replayer's words for a read not built (`read grant`, …).
//!
//! The kit names a thing by its seat or its id, and the driver chooses whom it is read as, and
//! aims a cancel at a task or a message, as the replayer's own driver does, from the kernel's
//! state. So the driver keeps that state beside the machine, folded by the kernel's `apply` from
//! the machine's own verdicts alone; it decides nothing, and no answer the kit compares is read
//! from it, but for what an item of a seat's news says of the fact it names: the items themselves,
//! and their marks, are the machine's.

mod door;
mod kit;
mod restore;
mod restores;

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};

use kernel::ledger;
use kernel::project::{Read, Seen, Thing};
use kernel::shape::ask::Reacted;
use kernel::shape::ledger::{Generation, Id, Meter, Name, Time};
use kernel::shape::parties::Principal;
use kernel::shape::rules::Reads;
use machine::{Admission, Failed, Machine, Pass, Refuses, Setting, Standing, courier};
use replay::driver::{Built, Driver, Fault, Observation};
use replay::form::{Query, words};
use replay::kernel::abstraction::Abstraction;
use replay::kernel::reader::reader;
use replay::kernel::{Kernel, observe, spell};
use serde_json::{Map, Value};
use store::{Advance, Anchor, MemoryAnchor};
use store_embedded::{Clock, Embedded, Memory};

/// The clock of one vector's store: the kit's time, which only a `time` step moves.
#[derive(Clone, Debug, Default)]
pub struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// One vector's space: the machine, its store's place and clock, and the kernel's state that its
/// verdicts fold to.
pub struct Space {
    machine: Machine<Embedded<Hands>, MemoryAnchor>,
    /// The store in memory, kept while the machine's handle on it stands, through which a
    /// backup and a restore are made (`restore`).
    place: Memory<Hands>,
    hands: Hands,
    folded: Kernel,
    /// The last backup, which a restore puts back (`restore`).
    kept: Option<restore::Kept>,
    /// The store's era: each restore begins the next.
    era: u64,
}

/// The kit through the machine. Each space's store in memory is named for the driver and the
/// count of the spaces it has made, since a name is one store's while it stands: drivers that run
/// at once in one process are given names of their own.
#[derive(Debug)]
pub struct MachineDriver {
    name: String,
    made: u64,
}

impl MachineDriver {
    /// A driver whose stores are named for `name`.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            made: 0,
        }
    }
}

impl Driver for MachineDriver {
    type State = Space;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Space>, Fault> {
        let folded = match replay::kernel::new(settings)? {
            Built::Answered(folded) => folded,
            Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
        };
        let hands = Hands::default();
        self.made = self.made.saturating_add(1);
        let named = format!("{}-{}", self.name, self.made);
        let place = Memory::new(&named, hands.clone()).map_err(fault)?;
        let anchor = MemoryAnchor::default();
        let first = Advance {
            generations: vec![(folded.start.space.clone(), Generation(1))],
            ..Advance::default()
        };
        answered(anchor.advance(first)).map_err(fault)?;
        let setting = Setting {
            space: folded.start.space.clone(),
            owner: folded.start.owner.clone(),
            standing: standing(&folded),
        };
        let machine = Machine::new(place.open().map_err(fault)?, anchor, setting);
        Ok(Built::Answered(Space {
            machine,
            place,
            hands,
            folded,
            kept: None,
            era: 0,
        }))
    }

    fn step(
        &mut self,
        mut space: Space,
        input: &Map<String, Value>,
    ) -> Result<Built<(Space, Observation)>, Fault> {
        match input.get("do").and_then(Value::as_str) {
            Some("time") => return Ok(time(space, input)),
            Some("courier") => return courier(space, input),
            Some(at @ ("door" | "card" | "reply")) => return door::step(space, at, input),
            Some("backup") => return restore::backup(space, input),
            Some("restore") => return restore::restore(space, input),
            Some("act") => {}
            Some(_) | None => return Ok(Built::NotBuilt(words(input))),
        }
        let id = format!("act-{}", space.folded.steps.saturating_add(1));
        let made = match spell::made(input, &space.folded.start.space, &id) {
            Built::Answered(made) => {
                match spell::aimed(made, |id| space.folded.state.facts.get(id)) {
                    Built::Answered(made) => made,
                    Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
                }
            }
            Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
        };
        match spell::gate(input) {
            Ok(None) => {}
            Ok(Some(_)) => {
                return Ok(Built::NotBuilt(format!(
                    "{}: a gate, which the machine does not rule",
                    words(input)
                )));
            }
            Err(what) => return Ok(Built::NotBuilt(format!("{}: {what}", words(input)))),
        }
        let acting = Principal(Name(made.credential.0.clone()));
        let content = serde_json::to_vec(input).map_err(|error| Fault(error.to_string()))?;
        let verdict = match answered(space.machine.admit(&acting, &made, &content)) {
            Ok(
                Admission::Landed { verdict, .. }
                | Admission::Retried { verdict }
                | Admission::Refused { verdict, .. },
            ) => *verdict,
            Ok(Admission::Chartered { role } | Admission::LimitChartered { line: role }) => {
                return Err(Fault(format!(
                    "{}: refused `chartered` by a machine made with no charter, at `{}`",
                    words(input),
                    role.0
                )));
            }
            Err(failed) => return stopped(&words(input), failed),
        };
        let observed = observe::observation(&verdict)?;
        space.folded.steps = space.folded.steps.saturating_add(1);
        space.folded.state = ledger::apply(space.folded.state, &verdict);
        Ok(Built::Answered((space, observed)))
    }

    fn read(&mut self, space: &Space, query: &Query) -> Result<Built<Value>, Fault> {
        replay::kernel::read(space, query)
    }
}

impl Space {
    /// The thing read through the machine, as the party the replayer's driver reads it as, and
    /// spelled by `spell`.
    fn spelled(
        &self,
        kind: &str,
        thing: Option<Thing>,
        spell: impl FnOnce(&Seen) -> Result<Value, Fault>,
    ) -> Result<Built<Value>, Fault> {
        let Some(thing) = thing else {
            return Ok(Built::NotBuilt(format!(
                "read {kind}: a thing that is no `<role>/<point>` or id"
            )));
        };
        let Some(reader) = reader(&self.folded, &thing) else {
            return Ok(Built::NotBuilt(format!(
                "read {kind}: a thing that no party attends to read"
            )));
        };
        let acting = Principal(Name(reader.credential.0.clone()));
        let read = Read { reader, of: thing };
        match answered(self.machine.read(&acting, &read)) {
            Ok(seen) => spell(&seen).map(Built::Answered),
            Err(failed) => stopped(&format!("read {kind}"), failed),
        }
    }

    fn seen(&self, kind: &str, thing: Option<Thing>) -> Result<Built<Value>, Fault> {
        self.spelled(kind, thing, observe::seen)
    }
}

impl Abstraction for Space {
    fn task(&self, task: &Value) -> Result<Built<Value>, Fault> {
        let read = self.seen("task", id(task).map(Thing::Task))?;
        observe::custodies::named(read, id(task).as_ref(), &self.folded.state)
    }

    fn set(&self, set: &Value) -> Result<Built<Value>, Fault> {
        self.seen("set", id(set).map(Thing::Set))
    }

    fn hold(&self, hold: &Value) -> Result<Built<Value>, Fault> {
        self.seen("hold", id(hold).map(Thing::Hold))
    }

    fn head(&self, head: &Value) -> Result<Built<Value>, Fault> {
        if let Some(set) = head.get("set") {
            return self.spelled("head", id(set).map(Thing::Set), observe::set_seen);
        }
        let seat = spell::seat(head, &self.folded.start.space);
        self.seen("head", seat.map(Thing::Head))
    }

    fn news(&self, news: &Value) -> Result<Built<Value>, Fault> {
        let seat = spell::seat(news, &self.folded.start.space);
        self.spelled("news", seat.map(Thing::News), |seen| {
            observe::news::seen(seen, &self.folded.state)
        })
    }

    fn seat(&self, seat: &Value) -> Result<Built<Value>, Fault> {
        let seat = spell::seat(seat, &self.folded.start.space);
        let read = self.seen("seat", seat.clone().map(Thing::Seat))?;
        Ok(observe::seat::named(
            read,
            seat.as_ref(),
            &self.folded.state,
        ))
    }

    fn message(&self, message: &Value) -> Result<Built<Value>, Fault> {
        self.seen("message", id(message).map(Thing::Message))
    }

    fn gated(&self, gated: &Value) -> Result<Built<Value>, Fault> {
        self.seen("gated", id(gated).map(Thing::Gated))
    }

    fn door(&self, door: &Value) -> Result<Built<Value>, Fault> {
        self.seen("door", id(door).map(Thing::Door))
    }

    fn wakes(&self, wakes: &Value) -> Result<Built<Value>, Fault> {
        let seat = spell::seat(wakes, &self.folded.start.space);
        self.seen("wakes", seat.map(Thing::Wakes))
    }

    fn budget(&self, budget: &Value, meter: &Value) -> Result<Built<Value>, Fault> {
        let meter = meter.as_str().map(|named| Meter(Name(named.to_owned())));
        let thing = id(budget)
            .zip(meter)
            .map(|(task, meter)| Thing::Budget(task, meter));
        self.seen("budget", thing)
    }

    fn turn(
        &self,
        turn: &Value,
        registration: &Value,
        incarnation: &Value,
    ) -> Result<Built<Value>, Fault> {
        let name = turn.as_str().map(|name| Name(name.to_owned()));
        let incarnation = incarnation.as_u64().map(Generation);
        let thing = id(registration).zip(incarnation).zip(name).map(
            |((registration, incarnation), name)| Thing::Turn(registration, incarnation, name),
        );
        self.seen("turn", thing)
    }
}

/// The kit's step `time`: the store's clock moves on by the advance, as the replayer's driver
/// moves its own.
fn time(mut space: Space, input: &Map<String, Value>) -> Built<(Space, Observation)> {
    let Some(advance) = input.get("advance").and_then(Value::as_u64) else {
        return Built::NotBuilt("time: an advance that is no whole number of seconds".to_owned());
    };
    let now = space
        .hands
        .0
        .fetch_add(advance, Ordering::SeqCst)
        .saturating_add(advance);
    space.folded.now = Time(now);
    Built::Answered((
        space,
        Observation {
            outcome: "ok".to_owned(),
            refusal: None,
            receipt: None,
            entries: Vec::new(),
        },
    ))
}

/// The most spaces one call of the courier's loop passes: the vector's one space.
const SPACES: usize = 1;

/// The kit's step `courier`: one pass of the machine's courier's loop over the vector's one space,
/// whose recorded entries the replayer's own `observe` spells, and which the kernel's `reacted`
/// folds into the driver's state; a pass that finds nothing due is `ok` and records nothing, and
/// one that held a fact at what the kernel has not built is not built, in the words of the first:
/// the vector states the whole pass.
fn courier(
    mut space: Space,
    input: &Map<String, Value>,
) -> Result<Built<(Space, Observation)>, Fault> {
    if let Some(field) = input.keys().find(|key| key.as_str() != "do") {
        return Ok(Built::NotBuilt(format!("courier: the field `{field}`")));
    }
    let passes = match answered(courier::pass(
        space.machine.store(),
        &[&space.machine],
        None,
        SPACES,
    )) {
        Ok(passes) => passes,
        Err(failed) => return stopped("courier", failed),
    };
    let reacted = match passes.spaces.into_iter().next().map(|passed| passed.pass) {
        Some(Ok(pass)) if !pass.held().is_empty() => {
            let words = pass.held().first().map(|held| held.words);
            return Ok(Built::NotBuilt(format!(
                "courier: {}",
                words.unwrap_or_default()
            )));
        }
        Some(Ok(Pass::Landed { reacted, .. })) => *reacted,
        Some(Ok(Pass::Quiet | Pass::Held(_))) | None => Reacted::default(),
        Some(Err(failed)) => return stopped("courier", failed),
    };
    let observed = observe::reacted(&reacted, &space.folded.state)?;
    space.folded.state = ledger::reacted(space.folded.state, &reacted);
    Ok(Built::Answered((space, observed)))
}

/// The lines that stand in the vector's space: each line admission reads that the kit's
/// settings leave, at its bound, as the replayer's driver gives the kernel its clauses, so that
/// the kit's values have one spelling.
fn standing(folded: &Kernel) -> Vec<Standing> {
    folded
        .start
        .clauses()
        .into_iter()
        .filter_map(|clause| match clause.reads {
            Reads::Line(line) => Some(Standing {
                guard: clause.name,
                line,
            }),
            Reads::Nothing => None,
        })
        .collect()
}

/// What the driver answers where the machine took a step or a read, in `words`, to no answer: a
/// stop where the machine has not built what it asks or the refusal it met, in its words (§13);
/// and a fault for anything
/// else, a refusal by the store among them, so that the vector fails and never leaves the kit's
/// reach as out of scope.
fn stopped<T>(words: &str, failed: Failed) -> Result<Built<T>, Fault> {
    match failed {
        Failed::NotBuilt(what)
        | Failed::PutBack(what)
        | Failed::Refuses(Refuses { words: what, .. }) => {
            Ok(Built::NotBuilt(format!("{words}: {what}")))
        }
        failed @ (Failed::Fault(_) | Failed::Store(_) | Failed::Unsure(_)) => {
            Err(Fault(format!("{words}: {failed:?}")))
        }
    }
}

fn id(value: &Value) -> Option<Id> {
    value.as_str().map(|text| Id(text.to_owned()))
}

fn fault(error: store::Error) -> Fault {
    Fault(format!("the store: {error:?}"))
}

/// The value of a future of the store in memory, which answers each call at its first poll.
fn answered<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a store in memory answers at the first poll"),
    }
}
