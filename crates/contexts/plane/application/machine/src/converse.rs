// SPDX-License-Identifier: Apache-2.0
//! A conversation with a decider of the kernel over the store: rounds of questions, each answered
//! from the store's reads at one head, until the decider gives its output (§8.1, step 2). The
//! first read pins the space's head; a read at another head ends the conversation, and its caller
//! reads the time again and starts anew from an empty table, so that nothing is decided on
//! answers read at two heads, or at a time from before the head it reads. A question
//! the machine has not built is left unanswered; a round whose every question is such stops the
//! act as not built, naming them.
//!
//! A conversation keeps what it read by id at its one head, so that no fact and no id's entries
//! are read twice in it; and the questions of a round that read by id are read together, in one
//! read of the facts and one of the entries, before each is answered (`answer::gather`). Several
//! deciders of one kind may converse side by side over one table, each round's questions asked
//! of them all answered together, so that N reads of one kind cost the store what one does.

use std::collections::{BTreeMap, BTreeSet};

use kernel::shape::ask::{Answers, Asked, Decider, Question, decide};
use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Signal, Space, Time};
use kernel::shape::parties::{Attributes, Principal};
use kernel::shape::rules::Clause;
use store::{Anchor, Anchored, Beside, Era, Ledger};

use crate::machine::{Case, Failed, Machine, PutBackTold, Refuses, Unreserved};

/// The attributes asserted for a conversation the seam asserts nothing for: a read's, a signal's
/// and each of the plane's own steps.
pub(crate) static UNASSERTED: Attributes = Attributes::new();

/// The most rounds a decider is given in one conversation.
pub(crate) const ROUNDS: usize = 16;

/// The most times an act is decided, or a read made, again from the time, the head having moved
/// under it. Each move is another writer's step landing first: in one process a write waits for
/// the one before it (`Machine::writers`), so only a writer of another process, or another machine on the same store, moves the
/// head under a write; a read waits for none, and any writer moves the head under it. Against
/// twelve senders at once, before writes waited, 16 tries left one act in six without an answer and
/// 64 one in six hundred.
pub(crate) const AGAIN: usize = 64;

/// Returns what a call answers once the head moved under it [`AGAIN`] times in a row: the store's
/// `unavailable`, as for a store that waited for its lock past its bound. Other writers' steps
/// landed first each time, so none of its tries landed its own, and the same call made again may
/// land; that is the store being busy, never a fault.
pub(crate) const fn overtaken() -> Failed {
    Failed::Store(store::Error::Unavailable)
}

/// Why an answer was not given: the head moved under the conversation, or the machine failed.
#[derive(Debug)]
pub(crate) enum Halt {
    /// A read found the space's head other than the one the conversation pinned.
    Moved,
    /// The machine failed.
    Failed(Failed),
}

impl From<Failed> for Halt {
    fn from(failed: Failed) -> Self {
        Self::Failed(failed)
    }
}

impl Halt {
    /// The halt of a fault in the machine's own words.
    pub(crate) const fn fault(words: String) -> Self {
        Self::Failed(Failed::Fault(words))
    }

    /// The halt of a call that writes, a commit or a keep, that the store failed: unsure where it
    /// did not answer, since what it was given may or may not be written; else the store's error.
    pub(crate) fn unwritten(error: store::Error) -> Self {
        if error == store::Error::Unavailable {
            Self::Failed(Failed::Unsure(error))
        } else {
            error.into()
        }
    }
}

impl From<Unreserved> for Halt {
    fn from(unreserved: Unreserved) -> Self {
        match unreserved {
            Unreserved::Moved => Self::Moved,
            Unreserved::Anchor(error) => error.into(),
        }
    }
}

impl From<store::Error> for Halt {
    fn from(error: store::Error) -> Self {
        Self::Failed(Failed::Store(error))
    }
}

/// Whether `head`, a space's as the store reads it, is behind `generation`, the anchor's of the
/// space: the anchor's write that begins a restore's reaction has moved it, and the reaction's
/// step has not landed (§9, clause 4). A space with no entry reads at generation 0, behind none of
/// its first generation, which its making gives it (`machine/space.rs`), so it is behind a later
/// one alone.
pub(crate) fn behind(head: Bookmark, generation: Generation) -> bool {
    head.generation.max(Generation(1)) < generation
}

/// What one conversation reads at and hands out: the acting principal, the time, the anchor as
/// it stood when the conversation began, the era and the head its first read pinned, the bytes it
/// read of what moves with no revision, and the most ids of each kind it handed.
#[derive(Debug)]
pub(crate) struct Asking<'a> {
    /// The principal that acts or reads.
    pub(crate) acting: &'a Principal,
    /// The attributes the identity seam asserts for the act, by name; none for a read, a signal
    /// and the plane's own steps (§2, §6.7).
    pub(crate) asserted: &'a Attributes,
    /// The store's time.
    pub(crate) now: Time,
    /// The anchor as the machine held it, each count at the ids made.
    pub(crate) anchored: Anchored,
    /// The anchor's generation of the space, which no head the conversation reads may be behind
    /// (`behind`); none where the anchor holds none, and for a restore's own reaction, which reads
    /// the head the restore left (`react/restored.rs`).
    pub(crate) generation: Option<Generation>,
    /// The era and the head the first read found.
    pub(crate) pinned: Option<(Era, Bookmark)>,
    /// The most ids of each kind handed, by the kind's word.
    pub(crate) handed: BTreeMap<Name, u32>,
    /// The clauses of the charter the store holds for the space, once a question read them: one
    /// read of each for the conversation, at its one head, whatever questions need them.
    pub(crate) charter: Option<Vec<Clause>>,
    /// What the conversation read of the facts' table by id, at its one head: the bytes kept under
    /// each id, or none where nothing is.
    pub(crate) rows: BTreeMap<Id, Option<Vec<u8>>>,
    /// The entries recorded under each id the conversation read them by, at its one head, the bytes
    /// of each in the order of their revisions.
    pub(crate) recorded: BTreeMap<Id, Vec<Vec<u8>>>,
    /// The bytes it read of each turn, cursor, heartbeat, door and card it answered, and of when each
    /// address it answered is looked at next.
    pub(crate) stood: Stood,
    /// What it tells where its first read finds the store or the anchor put back.
    pub(crate) put_back: PutBackTold,
    /// The one due row a courier's pass is made over, by its id in the facts' table, where it is
    /// made over one alone (`react.rs`); none for a pass over everything due, and for every other
    /// conversation.
    pub(crate) alone: Option<Id>,
}

/// The bytes a conversation read of each turn and each signal's last value it answered, or none
/// where none stood, by what each is found by. A pull and every other signal take no revision, so
/// what is written over one, or rests on one, says which one it was read at, and the store compares
/// bytes: those it holds, never the value spelled again, which a release that writes a later
/// spelling spells otherwise than the one that wrote them.
#[derive(Debug, Default)]
pub(crate) struct Stood {
    /// Each turn, by its key.
    pub(crate) turns: BTreeMap<(Id, Generation, Name), Option<Vec<u8>>>,
    /// Each signal's last value, by the signal and what it names.
    pub(crate) values: BTreeMap<(Signal, Id), Option<Vec<u8>>>,
}

impl Asking<'_> {
    /// Whether the conversation meets the due row `id`: each, but where it is over one alone.
    pub(crate) fn meets(&self, id: &Id) -> bool {
        self.alone.as_ref().is_none_or(|alone| alone == id)
    }

    /// The count of made ids of the kind `word` in `space` as the machine held it when the
    /// conversation began: the ids made, from which the next is made.
    pub(crate) fn count(&self, space: &Space, word: &Name) -> u64 {
        (self.anchored.counts)
            .get(&(space.clone(), word.clone()))
            .copied()
            .unwrap_or_default()
    }

    /// Pins the era and the head a read was made at, where nothing is pinned; else holds that
    /// they are the ones pinned.
    ///
    /// # Errors
    ///
    /// [`Halt::Moved`] where they are not; [`Failed::PutBack`] where the first read's era is not the
    /// anchor's, or its head is behind the anchor's generation: the store was restored, or put
    /// back, under this machine, which serves it no more, and which tells its host so, each time
    /// ([`PutBackTold`]). A restart's start records a restore owed its reaction, and refuses a store
    /// at an era before its anchor's (`Machine::restored`).
    pub(crate) fn pin(&mut self, era: Era, head: Bookmark) -> Result<(), Halt> {
        let generation = self.generation;
        match self.pinned {
            None if era != self.anchored.era
                || generation.is_some_and(|generation| behind(head, generation)) =>
            {
                self.put_back.tell();
                Err(Halt::Failed(Failed::PutBack(format!(
                    "the store reads at the era {}, the space at the generation {}, and the \
                     anchor holds the era {} and the generation {}: the store was restored or put \
                     back under this machine, which serves it no more: its next start records the \
                     restore owed, or refuses a store at an era before the anchor's",
                    era.0,
                    head.generation.0,
                    self.anchored.era.0,
                    generation.map_or(0, |generation| generation.0)
                ))))
            }
            None => {
                self.pinned = Some((era, head));
                Ok(())
            }
            Some(pinned) if pinned == (era, head) => Ok(()),
            Some(_) => Err(Halt::Moved),
        }
    }
}

/// What a conversation came to: the decider's output with what it was read at and the table it
/// was decided on, or where it stopped.
#[derive(Debug)]
pub(crate) enum Conversed<'a, O> {
    /// The decider gave its output.
    Gave {
        /// The output.
        output: O,
        /// What it was read at.
        asking: Box<Asking<'a>>,
        /// The answers it was decided on.
        known: Box<Answers>,
    },
    /// The decider stopped at a check not built, or asked only what the machine has not built:
    /// [`Failed::NotBuilt`]; or at a lookup that met what a check refuses, whose refusal it has not
    /// built: [`Failed::Refuses`].
    Stopped(Failed),
}

impl<S, A> Machine<S, A> {
    /// The most rounds it gives a decider in one conversation: [`ROUNDS`], or fewer where a test of
    /// this crate says so.
    fn most(&self) -> usize {
        self.rounds.min(ROUNDS)
    }

    /// The words of a conversation that met the cap of its rounds.
    fn capped_words(&self) -> String {
        format!("the decider gave no output in {} rounds", self.most())
    }

    /// Whether `failed` is a conversation's that met the cap of its rounds.
    pub(crate) fn capped(&self, failed: &Failed) -> bool {
        match failed {
            Failed::Fault(words) => *words == self.capped_words(),
            Failed::NotBuilt(_)
            | Failed::Refuses(_)
            | Failed::PutBack(_)
            | Failed::Store(_)
            | Failed::Unsure(_) => false,
        }
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Converses with the decider `D` over `happened`, as `acting`, for which the seam asserts
    /// `asserted`, at `now`, from an empty table and the anchor as it stands.
    ///
    /// # Errors
    ///
    /// [`Halt::Moved`] where a read finds the head other than the one the first pinned, so that
    /// the caller reads the time again and converses anew; else a [`Failed`] where a call of the
    /// store fails, the kernel's answers do not fit together, a read finds the space restored or
    /// unanchored, or the decider gives no output in the machine's rounds.
    pub(crate) async fn converse<'a, D: Decider>(
        &self,
        happened: &D::Happened,
        acting: &'a Principal,
        asserted: &'a Attributes,
        now: Time,
    ) -> Result<Conversed<'a, D::Output>, Halt> {
        let asking = self.asking(acting, asserted, now).await?;
        self.converse_over::<D>(happened, asking).await
    }

    /// Converses with the decider `D` over `happened` from `asking`, as [`Machine::converse`]
    /// does from what a conversation reads at.
    ///
    /// # Errors
    ///
    /// As [`Machine::converse`].
    pub(crate) async fn converse_over<'a, D: Decider>(
        &self,
        happened: &D::Happened,
        mut asking: Asking<'a>,
    ) -> Result<Conversed<'a, D::Output>, Halt> {
        let (mut ended, known) = self
            .rounds_each::<D>(std::slice::from_ref(happened), &mut asking)
            .await?;
        match ended.pop() {
            Some(Ended::Gave(output)) => Ok(Conversed::Gave {
                output,
                asking: Box::new(asking),
                known,
            }),
            Some(Ended::Stopped(what)) => Ok(Conversed::Stopped(what)),
            None => Err(Halt::fault("one decider came to no end".to_owned())),
        }
    }

    /// What a conversation as `acting`, for which the seam asserts `asserted`, at `now` reads at,
    /// before its first read: the anchor as the machine holds it, each count at the ids made
    /// (`machine/block.rs`), its generation of the space, and nothing pinned or handed.
    ///
    /// # Errors
    ///
    /// The anchor's error, where it cannot be read.
    pub(crate) async fn asking<'a>(
        &self,
        acting: &'a Principal,
        asserted: &'a Attributes,
        now: Time,
    ) -> Result<Asking<'a>, Halt> {
        let anchored = self.anchored().await?;
        Ok(Asking {
            acting,
            asserted,
            now,
            generation: anchored.generations.get(&self.setting.space).copied(),
            anchored,
            pinned: None,
            handed: BTreeMap::new(),
            charter: None,
            rows: BTreeMap::new(),
            recorded: BTreeMap::new(),
            stood: Stood::default(),
            put_back: self.put_back.clone(),
            alone: None,
        })
    }

    /// The rounds of one conversation with a decider of the kind `D` for each of `happened`, side by
    /// side, from one empty table: each round asks each decider that has come to no end yet, then
    /// answers the questions they asked, each once, in the order first asked, those that read by
    /// id gathered first into one read of each kind. A decider whose every question of a round the
    /// machine left unanswered stops as not built, naming them. Each comes to its own end, in the
    /// order of `happened`, and the table is the one they were decided on.
    pub(crate) async fn rounds_each<D: Decider>(
        &self,
        happened: &[D::Happened],
        asking: &mut Asking<'_>,
    ) -> Result<(Vec<Ended<D::Output>>, Box<Answers>), Halt> {
        let mut known = Answers::default();
        let mut ended: Vec<Option<Ended<D::Output>>> = happened.iter().map(|_| None).collect();
        for _ in 0..self.most() {
            let mut asked = Vec::new();
            for (one, end) in happened.iter().zip(ended.iter_mut()) {
                if end.is_some() {
                    continue;
                }
                match decide::<D>(one, asking.now, &known)
                    .map_err(|fault| Halt::fault(fault.0.to_owned()))?
                {
                    Asked::Output(output) => *end = Some(Ended::Gave(output)),
                    Asked::NotBuilt(what) => {
                        *end = Some(Ended::Stopped(Failed::NotBuilt(what.0.to_owned())));
                    }
                    Asked::Missed(missed) => {
                        *end = Some(Ended::Stopped(Failed::Refuses(Refuses::new(
                            Case::from(missed.missing),
                            missed.stop.0.to_owned(),
                        ))));
                    }
                    Asked::Questions(questions) => asked.push((end, questions)),
                }
            }
            if asked.is_empty() {
                let ended = ended.into_iter().flatten().collect();
                return Ok((ended, Box::new(known)));
            }
            let mut named = BTreeSet::new();
            let all: Vec<&Question> = (asked.iter())
                .flat_map(|(_, questions)| questions)
                .filter(|question| named.insert(*question))
                .collect();
            self.gather(asking, &all).await?;
            let mut unanswered = BTreeSet::new();
            for question in all {
                if !self.answer(asking, question, &mut known).await? {
                    unanswered.insert(question.clone());
                }
            }
            for (end, questions) in asked {
                if questions
                    .iter()
                    .all(|question| unanswered.contains(question))
                {
                    let named: Vec<String> = questions.iter().map(kind).collect();
                    let words = format!("the machine answers no question `{}`", named.join("`, `"));
                    *end = Some(Ended::Stopped(Failed::NotBuilt(words)));
                }
            }
        }
        Err(Halt::fault(self.capped_words()))
    }
}

/// What the rounds of one decider came to, among others of its kind.
#[derive(Debug)]
pub(crate) enum Ended<O> {
    /// Its output.
    Gave(O),
    /// Where it stopped: a check not built the decider stopped at, or the questions of its last
    /// round, where the machine answered none of them, [`Failed::NotBuilt`] in their words; or a
    /// lookup that met what a check refuses, whose refusal it has not built, [`Failed::Refuses`].
    Stopped(Failed),
}

/// The name of a question's kind.
fn kind(question: &Question) -> String {
    let named = format!("{question:?}");
    named.split('(').next().unwrap_or_default().to_owned()
}
