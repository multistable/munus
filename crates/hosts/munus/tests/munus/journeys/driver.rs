// SPDX-License-Identifier: Apache-2.0
//! The kit's driver in process: each call made through the machine, over the embedded store
//! opened in memory behind the storage suite's wrapper that injects faults, with a clock the
//! driver moves. It keeps nothing of what it was told but the clock and the count of its own
//! acts: every answer is the machine's, so that a journey judges the machine and not the driver,
//! The words served to the owner's seat that a task was set aside are read as the owner, as no
//! seat, through the machine's read made as the owner.
//!
//! Its space is `kit`, owned by `owner`, who declares the role `agent`, whose seats are keys and
//! open to any principal; an agent named `ana` is the principal `ana` at the seat `agent/ana`.
//! The space is as the machine makes one: the anchor holds its first generation, and the lines
//! that stand are those of §6.7 that a send meets, at their defaults. A store in memory
//! answers each call at its first poll, so each future is polled once, with no runtime. An act on
//! a task and an `attend` are made as the agent's own seat; its signals, a pull and a cursor, are
//! heard through the machine in `driver/showing.rs`.

pub(super) mod apart;
pub(super) mod http;
mod owner;
pub(super) mod paired;
mod released;
mod said;
mod showing;
mod space;
pub(super) mod unread;

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};

use kernel::acts::{Answering, Made, Releasing, Stated, Taking};
use kernel::project::owner::OwnerRead;
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::send::{Addressed, Send};
use kernel::seats::take::Take;
use kernel::shape::ledger::{Digest, Id, Name, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use kernel::shape::task::{self, By};
use kernel::shape::turn::Item;
use kit::{
    Address, Agent, Answer, Completion, Driver, Ending, Fault, Refusal, Remark, Remarks, Said,
    Sent, Shown, Task,
};
use machine::{Admission, Failed, Machine, Pass, Setting};
use store::{Advance, Anchor, Anchored, Checkpoint, Error, MemoryAnchor};
use store_embedded::{Clock, Embedded, Memory};
use store_suite::{Faults, Point};

use space::{OWNER, declare, owner, principal, seat, space};

/// The clock of the driver's store: it reads what the driver moved it to.
#[derive(Clone, Debug, Default)]
struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// The anchor in memory that every machine the driver starts shares, so that one started again
/// finds the counts of made ids and the generations the last one left.
#[derive(Clone, Debug, Default)]
struct Shared(Arc<MemoryAnchor>);

impl Anchor for Shared {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        self.0.read()
    }

    fn advance(
        &self,
        to: Advance,
    ) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        self.0.advance(to)
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        self.0.record(checkpoint)
    }
}

/// The space the driver opened: the machine, the place that keeps its store, the anchor, and the
/// clock.
struct Opened {
    machine: Machine<Faults<Embedded<Hands>>, Shared>,
    /// The store in memory, kept while a machine's handle on it stands, and across a restart.
    place: Memory<Hands>,
    anchor: Shared,
    hands: Hands,
}

impl Opened {
    /// A machine over a new handle on the store, behind a wrapper with no fault armed, sharing
    /// the anchor, serving the space as the machine makes one.
    fn machine(
        place: &Memory<Hands>,
        anchor: &Shared,
    ) -> Result<Machine<Faults<Embedded<Hands>>, Shared>, String> {
        let store = place
            .open()
            .map_err(|error| format!("the store: {error:?}"))?;
        let setting = Setting::new(space(), principal(OWNER));
        Ok(Machine::new(Faults::new(store), anchor.clone(), setting))
    }
}

/// The kit's driver in process.
pub struct InProcess {
    /// The name its store in memory is kept under, one store's while it stands.
    name: String,
    /// The space, once opened.
    opened: Option<Opened>,
    /// The acts the driver made, which name the ids of those its journey gives none.
    acts: u64,
}

impl InProcess {
    /// A driver whose store in memory is named `name`, which no other driver in the process may
    /// hold at once.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            opened: None,
            acts: 0,
        }
    }

    /// The space opened, or what the driver answers where none is.
    fn opened<T>(&self) -> Result<&Opened, Answer<T>> {
        self.opened
            .as_ref()
            .ok_or_else(|| Answer::Failed("the driver has opened no space".to_owned()))
    }

    /// Admits `stated` by `who`, as `seat`, under `id`, through the machine.
    fn admit(
        &self,
        who: &str,
        seat: Option<Seat>,
        id: &str,
        stated: Stated,
        content: &[u8],
    ) -> Result<Admission, Answer<Sent>> {
        let opened = self.opened()?;
        let made = Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            id: Id(id.to_owned()),
            digest: Digest(format!("{who}/{id}/{}", String::from_utf8_lossy(content))),
            stated,
        };
        answered(opened.machine.admit(&principal(who), &made, content)).map_err(failed)
    }

    /// Reads `thing` as `agent`, at its own seat, through the machine.
    fn read<T>(&self, agent: &Agent, thing: Thing) -> Result<Seen, Answer<T>> {
        let opened = self.opened()?;
        let read = Read {
            reader: Reader {
                credential: Credential(agent.0.clone()),
                seat: seat(&agent.0),
                capacity: None,
            },
            of: thing,
        };
        answered(opened.machine.read(&principal(&agent.0), &read)).map_err(failed)
    }

    /// Reads `thing` as the space's owner, as no seat, through the machine.
    fn read_as_owner<T>(&self, thing: Thing) -> Result<Seen, Answer<T>> {
        let opened = self.opened()?;
        let read = OwnerRead {
            credential: Credential(OWNER.to_owned()),
            space: space(),
            of: thing,
        };
        answered(opened.machine.read_as_owner(&principal(OWNER), &read)).map_err(failed)
    }

    /// The next id of the driver's own acts.
    fn next(&mut self) -> String {
        self.acts += 1;
        format!("kit-{}", self.acts)
    }
}

impl Driver for InProcess {
    fn open(&mut self) -> Answer<()> {
        let hands = Hands::default();
        let place = match Memory::new(&self.name, hands.clone()) {
            Ok(place) => place,
            Err(error) => return Answer::Failed(format!("the store: {error:?}")),
        };
        let anchor = Shared::default();
        let machine = match Opened::machine(&place, &anchor) {
            Ok(machine) => machine,
            Err(what) => return Answer::Failed(what),
        };
        if let Err(failed) = answered(machine.make()) {
            return self::failed(failed);
        }
        self.opened = Some(Opened {
            machine,
            place,
            anchor,
            hands,
        });
        let id = self.next();
        unit(self.admit(OWNER, None, &id, declare(), b""))
    }

    fn register(&mut self, agent: &Agent) -> Answer<()> {
        let id = self.next();
        let take = Stated::Take(Taking::Seat(Take {
            seat: seat(&agent.0),
            incarnation: None,
        }));
        unit(self.admit(&agent.0, None, &id, take, b""))
    }

    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        let now = match self.opened() {
            Ok(opened) => opened.hands.now().0,
            Err(answer) => return answer,
        };
        let send = Stated::Send(Send {
            to: Addressed::Seat(seat(&said.to.0)),
            content: Digest(said.text.clone()),
            deadline: Some(Time(now.saturating_add(said.within))),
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
        });
        let admitted = self.admit(
            &from.0,
            Some(seat(&from.0)),
            &said.id,
            send,
            said.text.as_bytes(),
        );
        match admitted {
            // A retry under its id is answered as the act it retries was (the machine's
            // `Retried`), so it reads as the first answer did.
            Ok(Admission::Landed { verdict, .. } | Admission::Retried { verdict }) => {
                match verdict.receipt.map(|receipt| receipt.refers) {
                    Some(Referred::One(task)) => Answer::Done(Sent { task: Task(task.0) }),
                    other @ (Some(Referred::Message(_) | Referred::Several(_)) | None) => {
                        Answer::Failed(format!(
                            "a send to one seat whose receipt refers to {other:?}"
                        ))
                    }
                }
            }
            Ok(Admission::Refused { verdict, .. }) => refused(&verdict.act),
            Ok(Admission::Chartered { role }) => chartered(&role),
            Err(answer) => answer,
        }
    }

    fn say(&mut self, from: &Agent, task: &Task, to: &Agent, remark: &Remark) -> Answer<()> {
        self.say_on(from, task, to, remark)
    }

    fn remarks(&mut self, agent: &Agent, task: &Task) -> Answer<Remarks> {
        self.remarks_on(agent, task)
    }

    fn take(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let id = self.next();
        let take = Stated::Take(Taking::Task(Id(task.0.clone())));
        unit(self.admit(&agent.0, Some(seat(&agent.0)), &id, take, b""))
    }

    fn pull(&mut self, agent: &Agent, turn: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        self.pulled(agent, turn, tasks)
    }

    fn cursor(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        self.shown_through(agent, task)
    }

    fn attend(&mut self, agent: &Agent, turn: &str) -> Answer<()> {
        let id = self.next();
        let attend = Stated::Attend(Name(turn.to_owned()));
        unit(self.admit(&agent.0, Some(seat(&agent.0)), &id, attend, b""))
    }

    fn answer(&mut self, agent: &Agent, task: &Task, id: &str, text: &str) -> Answer<()> {
        let answer = Stated::Answer(Answering::Task(Id(task.0.clone())));
        unit(self.admit(&agent.0, Some(seat(&agent.0)), id, answer, text.as_bytes()))
    }

    fn release(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let id = self.next();
        let release = Stated::Release(Releasing::Task(Id(task.0.clone())));
        unit(self.admit(&agent.0, Some(seat(&agent.0)), &id, release, b""))
    }

    fn advance(&mut self, seconds: u64) -> Answer<()> {
        match self.opened() {
            Ok(opened) => {
                opened.hands.0.fetch_add(seconds, Ordering::SeqCst);
                Answer::Done(())
            }
            Err(answer) => answer,
        }
    }

    fn courier(&mut self) -> Answer<()> {
        match self.opened() {
            Ok(opened) => match answered(opened.machine.react()) {
                Ok(pass) if !pass.held().is_empty() => {
                    let words = pass.held().first().map(|held| held.words);
                    Answer::NotBuilt(format!("the courier held: {}", words.unwrap_or_default()))
                }
                Ok(Pass::Quiet | Pass::Held(_) | Pass::Landed { .. }) => Answer::Done(()),
                Err(failed) => self::failed(failed),
            },
            Err(answer) => answer,
        }
    }

    fn endings(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let id = Id(task.0.clone());
        let served = match self.read(agent, Thing::Head(seat(&agent.0))) {
            Ok(Seen::Head(served)) => served
                .iter()
                .filter(|served| served.word == Item::Ending && served.fact == id)
                .count(),
            Ok(seen) => return Answer::Failed(format!("a head read as {seen:?}")),
            Err(answer) => return answer,
        };
        if served == 0 {
            return Answer::Done(Vec::new());
        }
        match self.read(agent, Thing::Task(id)) {
            Ok(Seen::Task {
                task: task::Task::Closed(closed),
                ..
            }) => Answer::Done(vec![ending(closed.ending); served]),
            Ok(seen) => Answer::Failed(format!("a task served as ended read as {seen:?}")),
            Err(answer) => answer,
        }
    }

    fn answer_read(&mut self, sender: &Agent, task: &Task) -> Answer<Option<String>> {
        self.answer_said(sender, task)
    }

    fn asides(&mut self, at: &Address, task: &Task) -> Answer<usize> {
        let served = match at {
            Address::Agent(agent) => match self.read(agent, Thing::Head(seat(&agent.0))) {
                Ok(Seen::Head(served)) => served,
                Ok(seen) => return Answer::Failed(format!("a head read as {seen:?}")),
                Err(answer) => return answer,
            },
            Address::Owner => match self.read_as_owner(Thing::Head(owner())) {
                Ok(Seen::Head(served)) => served,
                Ok(seen) => return Answer::Failed(format!("a head read as {seen:?}")),
                Err(answer) => return answer,
            },
        };
        let id = Id(task.0.clone());
        let asides = served.iter();
        Answer::Done(
            asides
                .filter(|served| (served.word, &served.fact) == (Item::Aside, &id))
                .count(),
        )
    }

    fn waiting(&mut self, agent: &Agent) -> Answer<usize> {
        match self.read(agent, Thing::Seat(seat(&agent.0))) {
            Ok(Seen::Seat {
                unattended, gated, ..
            }) => usize::try_from(unattended.saturating_add(gated)).map_or_else(
                |_| {
                    Answer::Failed(format!(
                        "a seat read as {unattended} unattended and {gated} gated"
                    ))
                },
                Answer::Done,
            ),
            Ok(seen) => Answer::Failed(format!("a seat read as {seen:?}")),
            Err(answer) => answer,
        }
    }

    fn waits(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        match self.read(sender, Thing::Task(Id(task.0.clone()))) {
            Ok(seen) => Answer::Done(matches!(
                seen,
                Seen::Task {
                    unattended: true,
                    ..
                }
            )),
            Err(answer) => answer,
        }
    }

    fn restart(&mut self) -> Answer<()> {
        let Some(opened) = self.opened.as_mut() else {
            return Answer::Failed("the driver has opened no space".to_owned());
        };
        match Opened::machine(&opened.place, &opened.anchor) {
            Ok(machine) => {
                opened.machine = machine;
                Answer::Done(())
            }
            Err(what) => Answer::Failed(what),
        }
    }

    fn arm(&mut self, fault: Fault) -> Answer<()> {
        match self.opened() {
            Ok(opened) => {
                opened.machine.store().arm(match fault {
                    Fault::LoseTheNextAnswer => Point::BeforeTheAnswer,
                    Fault::FailTheNextCommit => Point::BeforeTheCommit,
                });
                Answer::Done(())
            }
            Err(answer) => answer,
        }
    }
}

/// The kit's word for how a task ended.
const fn ending(ending: task::Ending) -> Ending {
    match ending {
        task::Ending::Completed(by) => Ending::Completed(match by {
            By::Answer => Completion::Answer,
            By::Attention => Completion::Attention,
            By::Report => Completion::Report,
        }),
        task::Ending::Refused(_) => Ending::Refused,
        task::Ending::Canceled(_) => Ending::Canceled,
        task::Ending::Expired => Ending::Expired,
    }
}

/// What the driver answers for an act that landed, where it gives nothing back.
fn unit(admitted: Result<Admission, Answer<Sent>>) -> Answer<()> {
    match admitted {
        Ok(Admission::Landed { .. } | Admission::Retried { .. }) => Answer::Done(()),
        Ok(Admission::Refused { verdict, .. }) => refused(&verdict.act),
        Ok(Admission::Chartered { role }) => chartered(&role),
        Err(answer) => match answer {
            Answer::Done(_) => Answer::Failed("an act answered twice".to_owned()),
            Answer::Refused(refusal) => Answer::Refused(refusal),
            Answer::Unsure => Answer::Unsure,
            Answer::Failed(what) => Answer::Failed(what),
            Answer::NotBuilt(what) => Answer::NotBuilt(what),
        },
    }
}

/// What the driver answers for a `rule` of `role` refused `chartered`, which its machine, made with
/// no charter, never refuses: a fault.
fn chartered<T>(role: &kernel::shape::ledger::Name) -> Answer<T> {
    Answer::Failed(format!(
        "the driver's machine declares no charter, yet refused a `rule` of `{}`",
        role.0
    ))
}

/// What the driver answers for a refused act: its code and its rule.
fn refused<T, E: std::fmt::Debug>(act: &Result<E, kernel::shape::machine::Refusal>) -> Answer<T> {
    match act {
        Err(refusal) => Answer::Refused(Refusal {
            code: refusal.code.0.clone(),
            rule: refusal.rule.as_ref().map(|rule| rule.0.clone()),
        }),
        Ok(entry) => Answer::Failed(format!("a refusal that carries the entry {entry:?}")),
    }
}

/// What the driver answers where the machine took a call to no answer.
fn failed<T>(failed: Failed) -> Answer<T> {
    match failed {
        Failed::NotBuilt(what) => Answer::NotBuilt(what),
        Failed::Unsure(_) => Answer::Unsure,
        Failed::Fault(what) => Answer::Failed(what),
        Failed::Store(error) => Answer::Failed(format!("the store: {error:?}")),
    }
}

/// The value of a future of the store in memory, which answers each call at its first poll.
fn answered<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a store in memory answers at the first poll"),
    }
}
