// SPDX-License-Identifier: Apache-2.0
//! What the driver answered while someone listens: the transcript beside a space, which a test
//! reads to put each question the driver answered beside an answer of its own, and how many of
//! each kind the decider asked, counted apart, so that the test can tell what it never saw.

use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::{Discriminant, discriminant};
use std::rc::Rc;

use kernel::shape::ask::{Answers, Question};

/// What the driver answered while someone listens: each question of the kinds its listener reads
/// and its answer alone, in the order it answered them, kept beside a space and no part of it. A
/// space made by [`crate::kernel::new`] listens to nothing; one given [`Transcript::listening`]
/// keeps what its clones are asked too, until [`Transcript::take`] takes it. A question of any
/// other kind is never kept, since a replay asks many more than a listener reads. Beside what it
/// keeps, it counts each question of every kind that a decider asked ([`Transcript::asked`]),
/// until [`Transcript::take_asked`] takes the count.
#[derive(Clone, Debug, Default)]
pub struct Transcript(Option<Listener>);

/// What a listening transcript writes: what it keeps, and what it counts, each its own.
#[derive(Clone, Debug)]
struct Listener {
    /// The kinds of question it keeps.
    kinds: Kinds,
    /// Each question of those kinds the driver answered, with its answer alone, in its order.
    kept: Rc<RefCell<Questioned>>,
    /// How many questions of each kind a decider asked.
    asked: Rc<RefCell<Asked>>,
}

/// How many questions of each kind a decider asked, by the kind: the variant of [`Question`].
pub type Asked = HashMap<Discriminant<Question>, usize>;

/// Each question the driver answered, with its answer alone, in its order.
pub type Questioned = Vec<(Question, Answers)>;

/// Whether a question is of a kind that a listener reads: the kinds it names.
pub type Kinds = fn(&Question) -> bool;

impl Transcript {
    /// Listens from now on to each question of the kinds `kinds` names.
    #[must_use]
    pub fn listening(kinds: Kinds) -> Self {
        Self(Some(Listener {
            kinds,
            kept: Rc::default(),
            asked: Rc::default(),
        }))
    }

    /// Takes what was written since the last take, and listens on.
    #[must_use]
    pub fn take(&self) -> Questioned {
        self.0
            .as_ref()
            .map_or_else(Questioned::new, |listener| listener.kept.take())
    }

    /// Takes how many questions of each kind were asked since the last take of it, and counts on.
    #[must_use]
    pub fn take_asked(&self) -> Asked {
        self.0
            .as_ref()
            .map_or_else(Asked::new, |listener| listener.asked.take())
    }

    /// Counts `question` as one a decider asked, of whatever kind, where it listens: written where
    /// the decider's questions are answered, before any answer, and apart from what it keeps.
    pub fn asked(&self, question: &Question) {
        if let Some(listener) = &self.0 {
            *listener
                .asked
                .borrow_mut()
                .entry(discriminant(question))
                .or_default() += 1;
        }
    }

    /// Whether this is `other`'s own listener, the one it was given, and not merely one that
    /// listens: what a test holds each space to, so that a space that stops carrying it is seen.
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(this), Some(other)) => Rc::ptr_eq(&this.kept, &other.kept),
            _ => false,
        }
    }

    /// Keeps `question` and its answer in `answers`, where it listens to its kind.
    pub(super) fn keep(&self, question: &Question, answers: &Answers) {
        if let Some(listener) = &self.0
            && (listener.kinds)(question)
        {
            let mut alone = Answers::default();
            alone.fill(question, answers);
            listener.kept.borrow_mut().push((question.clone(), alone));
        }
    }
}

/// Two spaces are the same whatever their transcripts hold: a transcript is no part of a space.
impl PartialEq for Transcript {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
