// SPDX-License-Identifier: Apache-2.0
//! A space the machine serves, for its tests: the embedded store in memory with a clock the test
//! moves, under the suite's wrapper that loses an answer and one that lets another writer in; an
//! anchor in memory; and a machine over them whose owner is `owner`; and the acts and reads of the
//! journey, each made through the machine. A store in memory answers each call at its first poll,
//! so the machine's futures are polled once, with no runtime.

mod kept;

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};
use std::thread;

use kernel::acts::rule::Rule;
use kernel::acts::{Answering, Made, Stated, Taking};
use kernel::admit::cursor::Sight;
use kernel::admit::pull::Fetch;
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::send::{Addressed, Send};
use kernel::saying::turn::{Pull, Show};
use kernel::seats::declare::Declaration;
use kernel::seats::take::Take;
use kernel::shape::ask::Heard;
use kernel::shape::ledger::{Bookmark, Digest, Entry, Generation, Id, Name, Revision, Space, Time};
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::seats::{Eligible, Seat};
use kernel::shape::turn::Turn;
use munus_machine::courier::{self, Passes};
use munus_machine::follow::Nudge;
use munus_machine::{Admission, Failed, Machine, Pass, Setting, Standing, spell};
use store::{Advance, Anchor, Due, Era, Fed, Feed, Followers, Ledger, Operator, TurnBy};
use store_embedded::{Clock, Embedded, Memory};
use store_suite::Faults;

use self::kept::Kept;
use crate::moving::{Moving, Shared};

/// The length of a day, which is the `repeats` line's window at its default (§6.7).
pub const DAY: u64 = 86_400;

/// A clock that reads what the test sets it to.
#[derive(Clone, Debug, Default)]
pub struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// The store the tests' machine writes through.
pub type Store = Moving<Faults<Embedded<Hands>>>;

/// A space the machine serves: the place its store is kept, the clock, the anchor, and the
/// machine.
pub struct World {
    /// The place, which keeps the store in memory while it stands.
    place: Memory<Hands>,
    /// The clock the store reads.
    hands: Hands,
    /// The anchor.
    anchor: Shared,
    /// The machine.
    pub machine: Machine<Store, Shared>,
    /// The acts made, for their ids.
    acts: u32,
}

/// Returns the name of a store of the calling test's own: its word and its thread, which no other
/// test has, so that tests at once in one process never meet under one word.
fn own(word: &str) -> String {
    format!("{word} of {:?}", thread::current().id())
}

impl World {
    /// A space named `work`, kept in memory under `name` and the calling thread, whose owner is
    /// `owner`, in which each line of `standing` stands; the machine made it, so the anchor names
    /// its first generation.
    pub fn new(name: &str, standing: Vec<Standing>) -> Self {
        let world = Self::unanchored(name, standing);
        answered(world.machine.make()).unwrap();
        world
    }

    /// The same space, its anchor holding no generation of it.
    pub fn unanchored(name: &str, standing: Vec<Standing>) -> Self {
        let hands = Hands::default();
        let place = Memory::new(&own(name), hands.clone()).unwrap();
        let anchor = Shared::default();
        let setting = Setting {
            space: space(),
            owner: principal("owner"),
            standing,
        };
        let store = Moving::new(Faults::new(place.open().unwrap()));
        Self {
            machine: Machine::new(store, anchor.clone(), setting),
            place,
            hands,
            anchor,
            acts: 0,
        }
    }

    /// Another handle on the same store, as a second server holds one: for what a test keeps beside
    /// the ledger that no act of the machine would.
    pub fn store(&self) -> Embedded<Hands> {
        self.place.open().unwrap()
    }

    /// Another machine on the same store and anchor, serving the same space: another writer.
    pub fn another(&self) -> Machine<Embedded<Hands>, Shared> {
        let setting = Setting {
            space: space(),
            owner: principal("owner"),
            standing: lines(),
        };
        Machine::new(self.place.open().unwrap(), self.anchor.clone(), setting)
    }

    /// Another machine on the same store, serving the same space, over a fresh anchor that names
    /// the space's first generation and no count of made ids: a restart whose anchor went back.
    pub fn over_a_fresh_anchor(&self) -> Machine<Embedded<Hands>, Shared> {
        let anchor = Shared::default();
        let first = Advance {
            generations: vec![(space(), Generation(1))],
            ..Advance::default()
        };
        answered(anchor.advance(first)).unwrap();
        let setting = Setting {
            space: space(),
            owner: principal("owner"),
            standing: lines(),
        };
        Machine::new(self.place.open().unwrap(), anchor, setting)
    }

    /// Another machine on the same store, serving the same space, over `anchor`: a restart whose
    /// anchor is another.
    pub fn over(&self, anchor: Shared) -> Machine<Embedded<Hands>, Shared> {
        let setting = Setting {
            space: space(),
            owner: principal("owner"),
            standing: lines(),
        };
        Machine::new(self.place.open().unwrap(), anchor, setting)
    }

    /// Another machine on the same store and anchor, serving the same space, which nudges its
    /// space through `nudge` for each step it lands.
    pub fn nudged<N: Nudge + std::marker::Send + Sync + 'static>(
        &self,
        nudge: N,
    ) -> Machine<Store, Shared> {
        let setting = Setting {
            space: space(),
            owner: principal("owner"),
            standing: lines(),
        };
        let store = Moving::new(Faults::new(self.place.open().unwrap()));
        Machine::new(store, self.anchor.clone(), setting).nudging(nudge)
    }

    /// The clock the store reads.
    pub fn clock(&self) -> Hands {
        self.hands.clone()
    }

    /// Sets the clock to `at`.
    pub fn at(&self, at: u64) {
        self.hands.0.store(at, Ordering::SeqCst);
    }

    /// A hand on the clock, to move it to `at` from another writer.
    pub fn hand(&self) -> impl Fn(u64) + std::marker::Send + 'static {
        let hands = self.hands.clone();
        move |at| hands.0.store(at, Ordering::SeqCst)
    }

    /// The anchor the machine and every other writer share.
    pub const fn anchor(&self) -> &Shared {
        &self.anchor
    }

    /// A backup of the store as it stands, kept in memory, which [`World::put_back`] restores.
    pub fn backed_up(&self) -> Kept {
        let mut kept = Kept::default();
        answered(self.place.open().unwrap().backup(&mut kept)).unwrap();
        kept
    }

    /// The same world, its machine telling `tell` where a call finds the store put back under it.
    pub fn telling_put_back(
        mut self,
        tell: impl Fn() + std::marker::Send + Sync + 'static,
    ) -> Self {
        self.machine = self.machine.telling_put_back(tell);
        self
    }

    /// Raises the anchor as `advance` says, as a restore's apply does before it puts a copy back.
    pub fn advanced(&self, advance: Advance) {
        answered(self.anchor.advance(advance)).unwrap();
    }

    /// Restores `kept` through the store's port under `era`, with no start after it.
    pub fn put_back(&self, mut kept: Kept, era: u64) {
        answered(self.place.open().unwrap().restore(&mut kept, Era(era))).unwrap();
    }

    /// Backs the store up and restores it at once under `era`, as an operator would after a loss.
    pub fn restored(&self, era: u64) {
        self.restorer(era)();
    }

    /// What backs the store up and restores it at once under `era`, to be armed at a point.
    pub fn restorer(&self, era: u64) -> impl FnOnce() + std::marker::Send + 'static {
        let store = self.place.open().unwrap();
        move || {
            let mut kept = Kept::default();
            answered(store.backup(&mut kept)).unwrap();
            answered(store.restore(&mut kept, Era(era))).unwrap();
        }
    }

    /// Each entry of the space's ledger by its id, with the content kept apart with it.
    pub fn contents(&self) -> Vec<(String, Vec<u8>)> {
        self.fed()
            .into_iter()
            .map(|fed| (spell::read_entry(&fed.written).unwrap().id.0, fed.content))
            .collect()
    }

    /// The space's ledger as a follower is fed it, from its start.
    fn fed(&self) -> Vec<Fed> {
        self.fed_in(&space())
    }

    /// The entries of the ledger of `space`, as a follower reads them from its start.
    fn fed_in(&self, space: &Space) -> Vec<Fed> {
        let follower = self.place.open().unwrap();
        let start = Bookmark {
            generation: Generation(0),
            revision: Revision(0),
        };
        match answered(follower.feed(space, start, 1_000)).unwrap() {
            Feed::Entries(fed) => fed,
            Feed::TooOld => panic!("the start of a ledger is never too old"),
        }
    }

    /// Makes an act by `who`, as `seat`, under the next id, through the machine.
    pub fn act(
        &mut self,
        who: &str,
        seat: Option<Seat>,
        stated: Stated,
    ) -> Result<Admission, Failed> {
        self.acts += 1;
        let made = made(who, seat, &format!("act-{}", self.acts), stated);
        answered(self.machine.admit(&principal(who), &made, b"content"))
    }

    /// Another machine on the same store and anchor, serving the same space under the setting a
    /// server's start makes (`Setting::new`), each line of §6.7 at its default: a restart of this
    /// release over a space an earlier one served.
    pub fn restarted(&self) -> Machine<Store, Shared> {
        let store = Moving::new(Faults::new(self.place.open().unwrap()));
        let setting = Setting::new(space(), principal("owner"));
        Machine::new(store, self.anchor.clone(), setting)
    }

    /// Another machine on the same store and anchor, serving the space `name`, which it made,
    /// so the anchor names its first generation, and whose owner is `owner`.
    pub fn serving(&self, name: &str) -> Machine<Store, Shared> {
        let setting = Setting {
            space: Space(Name(name.to_owned())),
            owner: principal("owner"),
            standing: lines(),
        };
        let store = Moving::new(Faults::new(self.place.open().unwrap()));
        let machine = Machine::new(store, self.anchor.clone(), setting);
        answered(machine.make()).unwrap();
        machine
    }

    /// Makes an act by `who`, as `seat`, under the next id, through `machine`, in its space `name`.
    pub fn act_in(
        &mut self,
        machine: &Machine<Store, Shared>,
        name: &str,
        who: &str,
        seat: Option<Seat>,
        stated: Stated,
    ) -> Result<Admission, Failed> {
        self.acts += 1;
        let mut made = made(who, seat, &format!("act-{}", self.acts), stated);
        made.space = Space(Name(name.to_owned()));
        answered(machine.admit(&principal(who), &made, b"content"))
    }

    /// The ledger of the space `name`, read back whole by a follower, in revision order.
    pub fn ledger_in(&self, name: &str) -> Vec<Entry> {
        (self.fed_in(&Space(Name(name.to_owned()))).iter())
            .map(|fed| spell::read_entry(&fed.written).unwrap())
            .collect()
    }

    /// One call of the courier's loop over the spaces `machines` serve, on the world's store, read
    /// on from `from` or from the start, at most `limit` spaces.
    pub fn courier(
        &self,
        machines: &[&Machine<Store, Shared>],
        from: Option<&Due>,
        limit: usize,
    ) -> Result<Passes, Failed> {
        answered(courier::pass(self.machine.store(), machines, from, limit))
    }

    /// Passes over the space once, as the courier, through the machine.
    pub fn react(&self) -> Result<Pass, Failed> {
        answered(self.machine.react())
    }

    /// The space's ledger, read back whole by a follower from its start, in revision order.
    pub fn ledger(&self) -> Vec<Entry> {
        self.fed()
            .iter()
            .map(|fed| spell::read_entry(&fed.written).unwrap())
            .collect()
    }

    /// Pulls as `who`, made as and at `seat`, the turn `turn` fetching the tasks `fetch`, through
    /// the machine.
    pub fn pull(&self, who: &str, seat: Seat, turn: &str, fetch: &[&str]) -> Result<Heard, Failed> {
        let pull = Pull {
            credential: Credential(who.to_owned()),
            seat: seat.clone(),
            at: seat,
            turn: name(turn),
            fetch: fetch.iter().map(|id| Id((*id).to_owned())).collect(),
        };
        answered(self.machine.signal::<Fetch>(&principal(who), &pull))
    }

    /// Reports as `who` that the task `task` was shown, a cursor shown through it, through the
    /// machine.
    pub fn show(&self, who: &str, task: &str) -> Result<Heard, Failed> {
        let show = Show {
            credential: Credential(who.to_owned()),
            task: Id(task.to_owned()),
        };
        answered(self.machine.signal::<Sight>(&principal(who), &show))
    }

    /// The turns that fetched the task `task`, as the store reads them back.
    pub fn shown(&self, task: &str) -> Vec<Turn> {
        let by = TurnBy::Fetched(Id(task.to_owned()));
        let read = answered(self.machine.store().turns(&space(), by)).unwrap();
        (read.turns.iter())
            .map(|kept| spell::read_turn(&kept.written).unwrap())
            .collect()
    }

    /// Reads `thing` as `who`, reading as `seat`, through the machine.
    pub fn read(&self, who: &str, seat: Seat, thing: Thing) -> Result<Seen, Failed> {
        let read = Read {
            reader: Reader {
                credential: Credential(who.to_owned()),
                seat,
                capacity: None,
            },
            of: thing,
        };
        answered(self.machine.read(&principal(who), &read))
    }
}

/// An act by `who`, as `seat`, under the id `id`, in the space.
pub fn made(who: &str, seat: Option<Seat>, id: &str, stated: Stated) -> Made {
    Made {
        credential: Credential(who.to_owned()),
        space: space(),
        seat,
        capacity: None,
        under: None,
        id: Id(id.to_owned()),
        digest: Digest(format!("{id}'s")),
        stated,
    }
}

/// The value of a future that answers at its first poll.
pub fn answered<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a store in memory answers at the first poll"),
    }
}

/// The lines of the journey's space: `repeats` at its default, a window of a day, the one line
/// of the machine's defaults (`Standing::defaults`) that its way through the machine reads.
pub fn lines() -> Vec<Standing> {
    (Standing::defaults().into_iter())
        .filter(|standing| standing.guard == name("repeats"))
        .collect()
}

/// A name.
pub fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// The space.
pub fn space() -> Space {
    Space(name("work"))
}

/// The principal named `who`.
pub fn principal(who: &str) -> Principal {
    Principal(name(who))
}

/// The seat of the role `agent` at `point`.
pub fn agent(point: &str) -> Seat {
    Seat {
        space: space(),
        role: name("agent"),
        point: name(point),
    }
}

/// The owner's declaration of the role `agent`: its seats are its keys, any principal eligible.
pub fn declare() -> Stated {
    declare_for(None)
}

/// The owner's declaration of the role `agent`, each hold of which ends `term` seconds after its
/// take, where a term is given.
pub fn declare_for(term: Option<u64>) -> Stated {
    Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: Declaration {
            keys: Some(true),
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: term.map(Time),
            delay: None,
            matching: None,
            keepalive: None,
        },
    })
}

/// A take of the seat `agent/<point>`, in its taker's own name.
pub fn register(point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: agent(point),
        incarnation: None,
    }))
}

/// A send of `content` to `to`, with nothing else stated.
pub fn send(to: Seat, content: &str) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(to),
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
    })
}

/// A take of the task `id`.
pub fn take(id: &str) -> Stated {
    Stated::Take(Taking::Task(Id(id.to_owned())))
}

/// An answer of the task `id`.
pub fn answer(id: &str) -> Stated {
    Stated::Answer(Answering::Task(Id(id.to_owned())))
}

/// An `attend` of the turn `turn`.
pub fn attend(turn: &str) -> Stated {
    Stated::Attend(name(turn))
}
