// SPDX-License-Identifier: Apache-2.0
//! The kernel's driver, and the place where the kernel's state is read as the kit reads it.
//!
//! The driver plays the kernel's caller and its store. For each input it spells the kit's step
//! as the kernel's act ([`spell`]), asks the kernel's decider of an act, [`kernel::admit::Admit`],
//! and answers each round's questions from the space it holds ([`answer`]) until the decider
//! gives its verdict; it folds the verdict into its state with the kernel's own
//! [`kernel::ledger::apply`]; and it spells the verdict as the step's observation ([`observe`]).
//! It makes what a caller makes: an act's id where a step states none, the ids the plane makes
//! for its facts, the time. It decides nothing: every outcome, entry, fact and view is a
//! decider's. An input the kernel's types cannot hold, and a check the kernel meets and has not
//! built, are not built, in the step's own words.
//!
//! A read is answered the same way, by the kernel's decider of a read,
//! [`kernel::project::Project`], over the same state and nothing else, so that a fault in the
//! state is seen at the step that makes it. Every read is a reader's (§8.3): the kit names none,
//! and the driver reads each thing as a party that §8.3 says sees its envelope: "A fact's
//! stakeholders, the parties that its envelope names, always see its envelope." The module
//! [`reader`](mod@reader) says which party for each thing; a gated act and the draw it holds are
//! read as its author, the one party §5 names that the kit's reads are made as. The envelope holds
//! every field the kit reads.
//! This is the driver's choice of a reader, and no rule of the kit; a thing that no such party
//! reads is not built.
//!
//! # How the driver grows
//!
//! The kit compares an implementation's state through what a party may read of it, after every
//! step. The kernel's state is mapped to those reads by its abstraction function: one method of
//! [`Abstraction`] for each kind of read the kit lists. Each answers not built until the kernel
//! can show the state it reads. To build one more:
//!
//! 1. give the kernel's state what the read shows, and the driver the inputs that move it, each
//!    spelled in [`spell`]; an input not yet built stays not built;
//! 2. write the one method of [`Abstraction`] for that kind, through the kernel's decider of a
//!    read, in the kit's words in [`observe`], and leave every other method as it is;
//! 3. see the vectors move from out of scope to passed, or to failed at their first
//!    difference, which is the kernel's to mend, and run
//!    `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`.

pub mod abstraction;
pub mod answer;
pub mod door;
pub mod due;
pub mod observe;
pub mod reader;
pub mod resource;
pub mod restore;
pub mod signal;
pub mod spell;
pub mod start;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::marker::PhantomData;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::ledger::{self, State};
use kernel::project::owner::{OwnerProject, OwnerRead};
use kernel::project::{Project, Read, Seen, Thing};
use kernel::rules::guards::{self, Guard};
use kernel::seats::read::owner;
use kernel::shape::ask::{Answers, Asked, Decider, Verdict, decide};
use kernel::shape::ledger::{Generation, Id, Meter, Name, Time};
use kernel::shape::parties::Credential;
use kernel::shape::rules::{Bound, Clause, Effect, Gate, Layer, Modal, Reads, RolloutState, Scope};
use serde_json::{Map, Value};

use crate::driver::{Built, Driver, Fault, Observation};
use crate::form::{Query, words};
pub use crate::kernel::abstraction::Abstraction;
use crate::kernel::answer::{Handed, Transcript};
use crate::kernel::reader::reader;
use crate::kernel::start::{GATE, Start};

/// The most rounds a decider is given before the driver gives up on it.
pub const ROUNDS: usize = 16;

/// The kernel's space, as its driver keeps it: where it started, the state its verdicts
/// folded, and, outside the revision, the counts of the ids it has made and of the steps taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Kernel {
    /// Where the space started: its owner and its lines.
    pub start: Start,
    /// The state, the fold of every verdict from the start.
    pub state: State,
    /// The ids made of each kind, by the kind's word.
    pub made: BTreeMap<String, u64>,
    /// The steps taken.
    pub steps: u64,
    /// The ledger's time.
    pub now: Time,
    /// What lies outside the ledger: the tokens runtimes were issued, and the resources.
    pub outside: resource::Outside,
    /// The copy the last backup took, which a restore puts back.
    pub backup: Option<Box<restore::Copy>>,
    /// What the driver answered of the space while someone listens, which is no part of it.
    pub transcript: Transcript,
}

impl Kernel {
    /// Returns the clauses in force in `scope`: the grammar's lines the space started with, then
    /// the clauses the space's acts put there, an owner's lines among them, which replace the
    /// grammar's for their guard (`guards::line`).
    #[must_use]
    pub fn rules(&self, scope: &Scope) -> Vec<Clause> {
        let mut clauses = self.start.clauses();
        clauses.extend(ledger::state::clauses(&self.state, scope).cloned());
        clauses
    }

    /// Returns the clauses that may match a send whose step states `gate`: the rules in force, and
    /// one clause of the space's charter in force that gates the send so. The kit's `gate` states
    /// what a rule decided, since an act waits because a rule says so (§5).
    #[must_use]
    pub fn gating(&self, gate: Gate) -> Vec<Clause> {
        let scope = Scope::Space(self.start.space.clone());
        let mut clauses = self.rules(&scope);
        clauses.push(Clause {
            name: Name(GATE.to_owned()),
            scope,
            layer: Layer::Charter,
            modal: Modal::Must,
            rollout: RolloutState::Enforce,
            reads: Reads::Nothing,
            effect: Effect::Gate(gate),
        });
        clauses
    }

    /// Returns the window of the repeats guard in force: what was recorded less than that length
    /// before counts (§6.2), the owner's length where one is set, else the grammar's; none where
    /// the guard has no line, or its line cannot be read, where the kernel's own read of it
    /// faults or stops.
    #[must_use]
    pub fn repeats(&self) -> Option<Time> {
        let rules = self.rules(&Scope::Space(self.start.space.clone()));
        match guards::line(&rules, Guard::Repeats).ok().flatten()?.bound {
            Bound::Length(window) => Some(window),
            Bound::Count(_)
            | Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Share(_) => None,
        }
    }
}

/// The kernel's state as a decider of a read `P` reads it: the abstraction function over a
/// space.
#[derive(Debug)]
pub struct Seeing<'a, P> {
    space: &'a Kernel,
    decider: PhantomData<P>,
}

impl<'a, P> Seeing<'a, P> {
    /// The space as `P` reads it.
    #[must_use]
    pub const fn new(space: &'a Kernel) -> Self {
        Self {
            space,
            decider: PhantomData,
        }
    }
}

impl<P: Decider<Happened = Read, Output = Seen>> Seeing<'_, P> {
    /// What `P` lets the thing's stakeholder see of it, spelled as the kit's read of `kind`.
    fn seen(&self, kind: &str, thing: Option<Thing>) -> Result<Built<Value>, Fault> {
        self.spelled(kind, thing, observe::seen)
    }

    /// What `P` lets the thing's stakeholder see of it, spelled by `spell` as the kit's read of
    /// `kind`.
    fn spelled(
        &self,
        kind: &str,
        thing: Option<Thing>,
        spell: fn(&Seen) -> Result<Value, Fault>,
    ) -> Result<Built<Value>, Fault> {
        let Some(thing) = thing else {
            return Ok(Built::NotBuilt(format!(
                "read {kind}: a thing that is no `<role>/<point>` or id"
            )));
        };
        let Some(reader) = reader(self.space, &thing) else {
            return Ok(Built::NotBuilt(format!(
                "read {kind}: a thing that no party attends to read"
            )));
        };
        let read = Read { reader, of: thing };
        let mut handed = Handed::new();
        match converse::<P>(&read, self.space, &mut handed)? {
            Built::Answered(seen) => spell(&seen).map(Built::Answered),
            Built::NotBuilt(what) => Ok(Built::NotBuilt(format!("read {kind}: {what}"))),
        }
    }
}

impl<P: Decider<Happened = Read, Output = Seen>> Abstraction for Seeing<'_, P> {
    fn task(&self, task: &Value) -> Result<Built<Value>, Fault> {
        self.seen("task", id(task).map(Thing::Task))
    }
    fn set(&self, set: &Value) -> Result<Built<Value>, Fault> {
        self.seen("set", id(set).map(Thing::Set))
    }
    fn hold(&self, hold: &Value) -> Result<Built<Value>, Fault> {
        self.seen("hold", id(hold).map(Thing::Hold))
    }
    fn head(&self, head: &Value) -> Result<Built<Value>, Fault> {
        // A set's head is read as `{"set": <id>}`: what is served to a set is kept in its tally.
        if let Some(set) = head.get("set") {
            return self.spelled("head", id(set).map(Thing::Set), observe::set_seen);
        }
        // The `owner` seat's head is read as `owner`, by the owner as no seat (§4.6).
        if head.as_str() == Some("owner") {
            let start = &self.space.start;
            let read = OwnerRead {
                credential: Credential(start.owner.0.0.clone()),
                space: start.space.clone(),
                of: Thing::Head(
                    owner(&Scope::Space(start.space.clone()))
                        .ok_or_else(|| Fault("a space with no `owner` seat".to_owned()))?,
                ),
            };
            return match converse::<OwnerProject>(&read, self.space, &mut Handed::new())? {
                Built::Answered(seen) => observe::seen(&seen).map(Built::Answered),
                Built::NotBuilt(what) => Ok(Built::NotBuilt(format!("read head: {what}"))),
            };
        }
        self.seen(
            "head",
            spell::seat(head, &self.space.start.space).map(Thing::Head),
        )
    }
    fn seat(&self, seat: &Value) -> Result<Built<Value>, Fault> {
        self.seen(
            "seat",
            spell::seat(seat, &self.space.start.space).map(Thing::Seat),
        )
    }
    fn wakes(&self, wakes: &Value) -> Result<Built<Value>, Fault> {
        self.seen(
            "wakes",
            spell::seat(wakes, &self.space.start.space).map(Thing::Wakes),
        )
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
    fn budget(&self, budget: &Value, meter: &Value) -> Result<Built<Value>, Fault> {
        let meter = meter.as_str().map(|named| Meter(Name(named.to_owned())));
        self.seen(
            "budget",
            id(budget)
                .zip(meter)
                .map(|(task, meter)| Thing::Budget(task, meter)),
        )
    }
    fn turn(
        &self,
        turn: &Value,
        registration: &Value,
        incarnation: &Value,
    ) -> Result<Built<Value>, Fault> {
        let name = turn.as_str().map(|name| Name(name.to_owned()));
        let incarnation = incarnation.as_u64().map(Generation);
        self.seen(
            "turn",
            id(registration).zip(incarnation).zip(name).map(
                |((registration, incarnation), name)| Thing::Turn(registration, incarnation, name),
            ),
        )
    }
}

/// The id a query names.
fn id(value: &Value) -> Option<Id> {
    value.as_str().map(|text| Id(text.to_owned()))
}

/// Calls the decider `D` until it gives its output, answering each round's questions from
/// `space`.
///
/// # Errors
///
/// A [`Fault`] where the decider's answers do not fit together, it asks what the driver does not
/// answer, or it gives no output in [`ROUNDS`] rounds.
pub fn converse<D: Decider>(
    happened: &D::Happened,
    space: &Kernel,
    handed: &mut Handed,
) -> Result<Built<D::Output>, Fault> {
    converse_from::<D>(happened, space, handed, Answers::default())
}

/// Calls the decider `D` as [`converse`] does, from a table that already holds `known`: what the
/// driver answers for the input before it is asked.
///
/// While the space's transcript listens, each question the decider asks is counted here
/// ([`Transcript::asked`]), by its kind, from the decider's own list and before any answer exists;
/// [`answer::answer`] writes the transcript after it answers, through the kinds its listener keeps.
/// The two are written in two places from two things, so a fault that loses or doubles a question
/// in the transcript, at reads, at steps or in a take, leaves the count as it was, and a listener
/// that puts the one beside the other sees it. An answer already in `known` is put with no
/// question asked, so neither holds it: only `Rules` is put so, by a gate. The count and the
/// transcript share one listener, the one the space carries, so a space that no longer carries it
/// loses a question from both alike, and only a listener that holds each space a step hands back
/// to the one it gave ([`Transcript::is`]) sees it.
///
/// # Errors
///
/// As [`converse`].
pub fn converse_from<D: Decider>(
    happened: &D::Happened,
    space: &Kernel,
    handed: &mut Handed,
    mut known: Answers,
) -> Result<Built<D::Output>, Fault> {
    for _ in 0..ROUNDS {
        match decide::<D>(happened, space.now, &known).map_err(|fault| Fault(fault.0.to_owned()))? {
            Asked::Output(output) => return Ok(Built::Answered(output)),
            Asked::NotBuilt(what) => return Ok(Built::NotBuilt(what.0.to_owned())),
            Asked::Questions(questions) => {
                for question in &questions {
                    space.transcript.asked(question);
                    answer::answer(space, handed, question, &mut known)?;
                }
            }
        }
    }
    Err(Fault(format!(
        "the decider gave no output in {ROUNDS} rounds"
    )))
}

/// Answers `query` from `state` by the one method of `state`'s abstraction for its kind.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together.
pub fn read(state: &impl Abstraction, query: &Query) -> Result<Built<Value>, Fault> {
    match query {
        Query::Task(task) => state.task(task),
        Query::Set(set) => state.set(set),
        Query::Hold(hold) => state.hold(hold),
        Query::Gated(gated) => state.gated(gated),
        Query::Budget { budget, meter } => state.budget(budget, meter),
        Query::Head(head) => state.head(head),
        Query::Door(door) => state.door(door),
        Query::Turn {
            turn,
            registration,
            incarnation,
        } => state.turn(turn, registration, incarnation),
        Query::Seat(seat) => state.seat(seat),
        Query::Wakes(wakes) => state.wakes(wakes),
        Query::Grant(grant) => state.grant(grant),
        Query::Measure {
            measure,
            by,
            absent,
        } => state.measure(measure, by, absent),
        Query::Record(record) => state.record(record),
        Query::Message(message) => state.message(message),
    }
}

/// Makes a fresh space under `settings`.
///
/// # Errors
///
/// None yet: a fault is kept for a driver that cannot make one.
pub fn new(settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
    Ok(match Start::new(settings) {
        Built::Answered(start) => Built::Answered(Kernel {
            start,
            state: State::default(),
            made: BTreeMap::new(),
            steps: 0,
            now: Time(0),
            outside: resource::Outside::default(),
            backup: None,
            transcript: Transcript::default(),
        }),
        Built::NotBuilt(what) => Built::NotBuilt(what),
    })
}

/// Returns the verdict that the decider of an act `A` gives one step over `space`, with the
/// ids it was handed, and applies nothing.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together.
pub fn verdict<A: Decider<Happened = Made, Output = Verdict>>(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Result<Built<(Verdict, Handed)>, Fault> {
    let id = format!("act-{}", space.steps.saturating_add(1));
    let made = match spell::made(step, &space.start.space, &id) {
        Built::Answered(made) => match spell::aimed(made, |id| space.state.facts.get(id)) {
            Built::Answered(made) => made,
            Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
        },
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
    };
    let known = match spell::gate(step) {
        Ok(gate) => answer::gated::ruled(space, gate),
        Err(what) => return Ok(Built::NotBuilt(format!("{}: {what}", words(step)))),
    };
    let mut handed = Handed::new();
    Ok(
        match converse_from::<A>(&made, space, &mut handed, known)? {
            Built::Answered(verdict) => Built::Answered((verdict, handed)),
            Built::NotBuilt(what) => Built::NotBuilt(format!("{}: {what}", words(step))),
        },
    )
}

/// Takes one step through the decider of an act `A`, and returns the space it leaves and its
/// observation: the verdict folded into the state by the kernel's own `apply`, and nothing else
/// but the counts of the ids made, only where the step records a fact under one, and of the steps, which stand
/// outside the revision.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together, or its verdict cannot be spelled.
pub fn step<A: Decider<Happened = Made, Output = Verdict>>(
    mut space: Kernel,
    step: &Map<String, Value>,
) -> Result<Built<(Kernel, Observation)>, Fault> {
    let (verdict, handed) = match verdict::<A>(&space, step)? {
        Built::Answered(decided) => decided,
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
    };
    let observed = observe::observation(&verdict)?;
    for (kind, highest) in recorded(&verdict, handed.keys()) {
        let made = space.made.entry(kind).or_default();
        *made = (*made).max(highest);
    }
    space.steps = space.steps.saturating_add(1);
    space.state = ledger::apply(space.state, &verdict);
    Ok(Built::Answered((space, observed)))
}

/// The highest id of each kind of `kinds` among the facts `verdict` records: what the count of
/// that kind moves to. An id is made only where the step records a fact under it, as the model
/// makes one only as its act is recorded (a hold as its take is admitted, one past the holds the
/// ledger holds; a gated act as it is gated; a message, a task and a set as they are recorded).
/// An id the decider was handed and that its refusal, or a take that renews, never used is not
/// made, so a hold's count, which a backup copies and a restore puts back (§9, clause 3), is the
/// model's.
fn recorded<'k>(verdict: &Verdict, kinds: impl Iterator<Item = &'k String>) -> Vec<(String, u64)> {
    kinds
        .filter_map(|kind| {
            let word = Name(kind.clone());
            (verdict.facts.iter())
                .filter_map(ledger::state::id)
                .filter_map(|id| id.count_of(&word))
                .max()
                .map(|highest| (kind.clone(), highest))
        })
        .collect()
}

/// The kernel's driver: its decider of an act and of a read, the kernel's own.
#[derive(Clone, Copy, Debug, Default)]
pub struct KernelDriver;

impl Driver for KernelDriver {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        new(settings)
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        if let Some(moved) = due::time(&space, input) {
            return Ok(moved);
        }
        if let Some(passed) = due::courier(&space, input) {
            return passed;
        }
        if let Some(taken) = restore::step(&space, input) {
            return taken;
        }
        if let Some(heard) = signal::step(&space, input).or_else(|| door::step(&space, input)) {
            return heard.map(resource::issued);
        }
        if let Some(shown) = resource::step(&space, input) {
            return Ok(shown);
        }
        step::<Admit>(space, input).map(resource::issued)
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        read(&Seeing::<Project>::new(space), query)
    }
}
