// SPDX-License-Identifier: Apache-2.0
//! A conversation with a decider of the kernel over the store: rounds of questions, each answered
//! from the store's reads at one head, until the decider gives its output (§8.1, step 2). The
//! first read pins the space's head; a read at another head ends the conversation, and its caller
//! reads the time again and starts anew from an empty table, so that nothing is decided on
//! answers read at two heads, or at a time from before the head it reads. A question
//! the machine has not built is left unanswered; a round whose every question is such stops the
//! act as not built, naming them. The courier's pass may leave facts out of what is answered as
//! due, to decide again without what it holds (`react`).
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

use crate::machine::{Failed, Machine};

/// The attributes asserted for a conversation the seam asserts nothing for: a read's, a signal's
/// and each of the plane's own steps.
pub(crate) static UNASSERTED: Attributes = Attributes::new();

/// The most rounds a decider is given in one conversation.
pub(crate) const ROUNDS: usize = 16;

/// The most times an act is decided, or a read made, again from the time, the head having moved
/// under it. Each move is another writer's step landing first, so a call that loses a round
/// against a dozen writers at once loses the next most of the time: against twelve senders at
/// once, 16 tries left one act in six without an answer and 64 one in six hundred, in the same
/// time for them all, since each try spent here spares its caller a pause and a call again.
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

impl From<store::Error> for Halt {
    fn from(error: store::Error) -> Self {
        Self::Failed(Failed::Store(error))
    }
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
    /// The anchor as it stood.
    pub(crate) anchored: Anchored,
    /// The era and the head the first read found.
    pub(crate) pinned: Option<(Era, Bookmark)>,
    /// The most ids of each kind handed, by the kind's word.
    pub(crate) handed: BTreeMap<Name, u32>,
    /// The clauses of the charter the store holds for the space, once a question read them: one
    /// read of each for the conversation, at its one head, whatever questions need them.
    pub(crate) charter: Option<Vec<Clause>>,
    /// The facts left out of what is answered as due: what the courier's pass holds.
    pub(crate) left: Vec<Id>,
    /// What the conversation read of the facts' table by id, at its one head: the bytes kept under
    /// each id, or none where nothing is.
    pub(crate) rows: BTreeMap<Id, Option<Vec<u8>>>,
    /// The entries recorded under each id the conversation read them by, at its one head, the bytes
    /// of each in the order of their revisions.
    pub(crate) recorded: BTreeMap<Id, Vec<Vec<u8>>>,
    /// The bytes it read of each turn, cursor and heartbeat it answered.
    pub(crate) stood: Stood,
}

/// The bytes a conversation read of each turn and each signal's last value it answered, or none
/// where none stood, by what each is found by. A pull, a cursor and a heartbeat take no revision, so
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
    /// The anchor's count of made ids of the kind `word` in `space`, as it stood when the
    /// conversation began.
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
    /// [`Halt::Moved`] where they are not; not built, where the first read's era is not the
    /// anchor's, the store having been restored.
    pub(crate) fn pin(&mut self, era: Era, head: Bookmark) -> Result<(), Halt> {
        match self.pinned {
            None if era != self.anchored.era => Err(Halt::Failed(Failed::NotBuilt(format!(
                "the store reads at the era {}, and the anchor holds {}: the space was restored, \
                 and the machine has not built a restore's own entry",
                era.0, self.anchored.era.0
            )))),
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
/// was decided on, or the words of a check or a question not built.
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
    /// The decider stopped at a check not built, or asked only what the machine has not built.
    Stopped(String),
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
    /// unanchored, or the decider gives no output in [`ROUNDS`] rounds.
    pub(crate) async fn converse<'a, D: Decider>(
        &self,
        happened: &D::Happened,
        acting: &'a Principal,
        asserted: &'a Attributes,
        now: Time,
    ) -> Result<Conversed<'a, D::Output>, Halt> {
        let mut asking = self.asking(acting, asserted, now).await?;
        Ok(match self.rounds::<D>(happened, &mut asking).await? {
            Rounds::Gave(output, known) => Conversed::Gave {
                output,
                asking: Box::new(asking),
                known,
            },
            Rounds::Stopped(what, _) => Conversed::Stopped(what),
        })
    }

    /// What a conversation as `acting`, for which the seam asserts `asserted`, at `now` reads at,
    /// before its first read: the anchor as it stands, and nothing pinned or handed.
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
        Ok(Asking {
            acting,
            asserted,
            now,
            anchored: self.anchor.read().await?,
            pinned: None,
            handed: BTreeMap::new(),
            charter: None,
            left: Vec::new(),
            rows: BTreeMap::new(),
            recorded: BTreeMap::new(),
            stood: Stood::default(),
        })
    }

    /// The rounds of one conversation, from an empty table.
    pub(crate) async fn rounds<D: Decider>(
        &self,
        happened: &D::Happened,
        asking: &mut Asking<'_>,
    ) -> Result<Rounds<D::Output>, Halt> {
        let (mut ended, known) = self
            .rounds_each::<D>(std::slice::from_ref(happened), asking)
            .await?;
        match ended.pop() {
            Some(Ended::Gave(output)) => Ok(Rounds::Gave(output, known)),
            Some(Ended::Stopped(what, questions)) => Ok(Rounds::Stopped(what, questions)),
            None => Err(Halt::fault("one decider came to no end".to_owned())),
        }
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
        for _ in 0..ROUNDS {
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
                        *end = Some(Ended::Stopped(what.0.to_owned(), Vec::new()));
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
                    *end = Some(Ended::Stopped(words, questions));
                }
            }
        }
        Err(Halt::fault(capped_words()))
    }
}

/// The words of a conversation that met the cap of [`ROUNDS`] rounds.
fn capped_words() -> String {
    format!("the decider gave no output in {ROUNDS} rounds")
}

/// Whether `failed` is a conversation's that met the cap of [`ROUNDS`] rounds.
pub(crate) fn capped(failed: &Failed) -> bool {
    match failed {
        Failed::Fault(words) => *words == capped_words(),
        Failed::NotBuilt(_) | Failed::Store(_) | Failed::Unsure(_) => false,
    }
}

/// What the rounds of one decider came to, among others of its kind.
#[derive(Debug)]
pub(crate) enum Ended<O> {
    /// Its output.
    Gave(O),
    /// The words of what was not built, and the questions of the last round where the machine
    /// answered none of them; none where the decider stopped at a check.
    Stopped(String, Vec<Question>),
}

/// What the rounds of one conversation came to.
#[derive(Debug)]
pub(crate) enum Rounds<O> {
    /// The output, and the answers it was decided on.
    Gave(O, Box<Answers>),
    /// The words of what was not built, and the questions of the last round where the machine
    /// answered none of them; none where the decider stopped at a check.
    Stopped(String, Vec<Question>),
}

/// The name of a question's kind.
fn kind(question: &Question) -> String {
    let named = format!("{question:?}");
    named.split('(').next().unwrap_or_default().to_owned()
}
