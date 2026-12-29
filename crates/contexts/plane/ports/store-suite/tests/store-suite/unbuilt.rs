// SPDX-License-Identifier: Apache-2.0
//! A store that has built nothing: it answers every call of every group, and of the anchor, as
//! not built (§13), as an implementation built in parts does, and keeps the name of each call it
//! was asked.
//!
//! It implements no clause, is no store, and leaves these tests for no crate. It is the one
//! backend against which the suite proves that its clauses fail.

use std::collections::VecDeque;
use std::future::ready as answer;
use std::sync::{Arc, Mutex, PoisonError};

use kernel::shape::ledger::{
    Bookmark, Grouped, Id, Measure, Name, Revision, Signal, Space, Time, Window,
};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use kernel::shape::seats::{Region, Seat};
use munus_store_suite::Factory;
use munus_store_suite::kills::{Acknowledges, Child, Ended, Ends, Word};
use store::{
    Advance, Anchor, Anchored, Backed, Begun, Beside, By, Capability, Checkpoint, Commit, Contents,
    Counted, Courier, Due, Era, Error, Feed, Followers, Keep, Kept, Ledger, Operator, Read,
    SeatHead, Sink, Step, Store, Summed, Supply, Turn, TurnBy, Turns, ValueOver, Work,
};

/// The names of the calls a store was asked, in their order, shared with whoever reads them.
pub type Asked = Arc<Mutex<Vec<&'static str>>>;

/// A factory of stores that have built nothing, each lacking the capabilities given, and every
/// one keeping the calls it is asked in one list.
pub struct Unbuilt {
    /// What each store it opens says it lacks.
    lacks: &'static [Capability],
    /// The calls every store it opened was asked.
    asked: Asked,
    /// What each child it starts says, and whether the signal ends it; or none, where it starts
    /// no child.
    script: Option<Ended>,
}

impl Unbuilt {
    /// Returns a factory whose stores lack the capabilities given.
    pub fn lacking(lacks: &'static [Capability]) -> Self {
        Self {
            lacks,
            asked: Arc::default(),
            script: None,
        }
    }

    /// Returns a factory of stores that have built nothing, lacking nothing, whose every child
    /// says the words of the script and is or is not ended by the signal, as it says.
    pub fn scripted(script: Ended) -> Self {
        Self {
            script: Some(script),
            ..Self::lacking(&[])
        }
    }

    /// Returns the calls every store it opened was asked, as they come.
    pub fn asked(&self) -> Asked {
        Arc::clone(&self.asked)
    }
}

impl Factory for Unbuilt {
    type Place = ();
    type Opened = Nothing;

    fn place(&self) -> impl Future<Output = Result<(), Error>> + Send {
        answer(Ok(()))
    }

    fn open(&self, (): &()) -> impl Future<Output = Result<Nothing, Error>> + Send {
        answer(Ok(Nothing {
            lacks: self.lacks,
            asked: Arc::clone(&self.asked),
        }))
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        work
    }
}

impl Ends for Unbuilt {
    type Child = Script;

    fn start(
        &self,
        (): &(),
        _: Acknowledges,
    ) -> impl Future<Output = Result<Script, Error>> + Send {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push("start");
        answer(match &self.script {
            Some(script) => Ok(Script {
                said: script.said.clone().into(),
                killed: script.killed,
                asked: Arc::clone(&self.asked),
            }),
            None => Err(Error::NotBuilt),
        })
    }

    fn sound(&self, (): &()) -> impl Future<Output = Result<(), Error>> + Send {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push("sound");
        answer(Err(Error::NotBuilt))
    }
}

/// A child that says the words of its script, and is or is not ended by the signal; it keeps
/// each word it said before it was ended, as `said`, and its end, as `end`, among the calls.
pub struct Script {
    /// The words still to say.
    said: VecDeque<Word>,
    /// Whether the signal ends it.
    killed: bool,
    /// The calls of the factory that started it.
    asked: Asked,
}

impl Script {
    /// Keeps the name of a call among the factory's calls.
    fn ask(&self, call: &'static str) {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(call);
    }
}

impl Child for Script {
    fn said(&mut self) -> impl Future<Output = Result<Option<Word>, Error>> + Send {
        let word = self.said.pop_front();
        if word.is_some() {
            self.ask("said");
        }
        answer(Ok(word))
    }

    fn end(self, _: u64) -> impl Future<Output = Result<Ended, Error>> + Send {
        self.ask("end");
        answer(Ok(Ended {
            said: self.said.into(),
            killed: self.killed,
        }))
    }
}

/// A store that has built nothing, and keeps the name of each call it was asked.
pub struct Nothing {
    /// What it says it lacks.
    lacks: &'static [Capability],
    /// The calls it was asked.
    asked: Asked,
}

impl Nothing {
    /// Returns a store that has built nothing and lacks the capabilities given.
    pub fn lacking(lacks: &'static [Capability]) -> Self {
        Self {
            lacks,
            asked: Arc::default(),
        }
    }

    /// Returns the calls it was asked, as they come.
    pub fn asked(&self) -> Asked {
        Arc::clone(&self.asked)
    }

    /// Keeps the call's name, and answers that it is not built.
    fn not_built<T>(&self, call: &'static str) -> std::future::Ready<Result<T, Error>> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(call);
        answer(Err(Error::NotBuilt))
    }
}

impl Ledger for Nothing {
    fn read(&self, _: &Space, _: By) -> impl Future<Output = Result<Read, Error>> + Send {
        self.not_built("read")
    }

    fn sum(
        &self,
        _: &Space,
        _: &Measure,
        _: &[Grouped],
        _: Window,
        _: Time,
    ) -> impl Future<Output = Result<Summed, Error>> + Send {
        self.not_built("sum")
    }

    fn served(&self, _: &Space, _: &Seat) -> impl Future<Output = Result<SeatHead, Error>> + Send {
        self.not_built("served")
    }

    fn begun(&self, _: &Space, _: &Region) -> impl Future<Output = Result<Begun, Error>> + Send {
        self.not_built("begun")
    }

    fn worked(&self, _: &Space, _: &Id) -> impl Future<Output = Result<Work, Error>> + Send {
        self.not_built("worked")
    }

    fn counted(
        &self,
        _: &Space,
        _: (&Measure, &[Grouped]),
        _: Option<Window>,
        _: Time,
        _: Option<&Id>,
    ) -> impl Future<Output = Result<Counted, Error>> + Send {
        self.not_built("counted")
    }

    fn turns(&self, _: &Space, _: TurnBy) -> impl Future<Output = Result<Turns, Error>> + Send {
        self.not_built("turns")
    }

    fn contents(
        &self,
        _: &Space,
        _: &[Bookmark],
    ) -> impl Future<Output = Result<Contents, Error>> + Send {
        self.not_built("contents")
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        self.not_built("time")
    }

    fn commit(&self, _: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        self.not_built("commit")
    }
}

impl Beside for Nothing {
    fn keep(
        &self,
        _: &Space,
        _: Signal,
        _: &Id,
        _: Kept,
        _: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.not_built("keep")
    }

    fn pull(
        &self,
        _: &Space,
        _: Turn,
        _: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        self.not_built("pull")
    }

    fn keep_over(
        &self,
        _: &Space,
        _: (Signal, &Id),
        _: Kept,
        _: Bookmark,
        _: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        self.not_built("keep_over")
    }

    fn keep_each(
        &self,
        _: &Space,
        _: Vec<(ValueOver, Kept)>,
        _: Bookmark,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        self.not_built("keep_each")
    }

    fn signal(
        &self,
        _: &Space,
        _: Signal,
        _: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send {
        self.not_built("signal")
    }

    fn count(
        &self,
        _: &Space,
        _: &Refusal,
        _: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send {
        self.not_built("count")
    }

    fn refusals(&self, _: &Space) -> impl Future<Output = Result<Vec<(Name, u64)>, Error>> + Send {
        self.not_built("refusals")
    }

    fn keep_last_able(&self, _: &Space, _: Time) -> impl Future<Output = Result<(), Error>> + Send {
        self.not_built("keep_last_able")
    }

    fn last_able(&self, _: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send {
        self.not_built("last_able")
    }
}

impl Courier for Nothing {
    fn due(
        &self,
        _: Time,
        _: Option<&Due>,
        _: usize,
    ) -> impl Future<Output = Result<Vec<Due>, Error>> + Send {
        self.not_built("due")
    }
}

impl Followers for Nothing {
    fn feed(
        &self,
        _: &Space,
        _: Bookmark,
        _: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        self.not_built("feed")
    }

    fn save(
        &self,
        _: &Name,
        _: &Space,
        _: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.not_built("save")
    }

    fn cursor(
        &self,
        _: &Name,
        _: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        self.not_built("cursor")
    }
}

impl Operator for Nothing {
    fn backup<S: Sink + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.not_built("backup")
    }

    fn restore<S: Supply + Send>(
        &self,
        _: &mut S,
        _: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.not_built("restore")
    }

    fn export<S: Sink + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.not_built("export")
    }

    fn import<S: Supply + Send>(
        &self,
        _: &mut S,
        _: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.not_built("import")
    }

    fn backed<S: Supply + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Backed, Error>> + Send {
        self.not_built("backed")
    }

    fn past(&self, _: &Space, _: Revision) -> impl Future<Output = Result<u64, Error>> + Send {
        self.not_built("past")
    }
}

impl Anchor for Nothing {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.not_built("anchor read")
    }

    fn advance(&self, _: Advance) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.not_built("advance")
    }

    fn record(&self, _: Checkpoint) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.not_built("record")
    }
}

impl Store for Nothing {
    fn lacks(&self) -> &[Capability] {
        self.lacks
    }
}

/// Bytes that go nowhere and come from nowhere, for the operator's calls.
pub struct Nowhere;

impl Sink for Nowhere {
    fn write(&mut self, _: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

impl Supply for Nowhere {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}
