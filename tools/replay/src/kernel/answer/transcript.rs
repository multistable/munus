// SPDX-License-Identifier: Apache-2.0
//! What the driver answered while someone listens: the transcript beside a space, which a test
//! reads to put each question the driver answered beside an answer of its own.

use std::cell::RefCell;
use std::rc::Rc;

use kernel::shape::ask::{Answers, Question};

/// What the driver answered while someone listens: each question of the kinds its listener reads
/// and its answer alone, in the order it answered them, kept beside a space and no part of it. A
/// space made by [`crate::kernel::new`] listens to nothing; one given [`Transcript::listening`]
/// keeps what its clones are asked too, until [`Transcript::take`] takes it. A question of any
/// other kind is never kept, since a replay asks many more than a listener reads.
#[derive(Clone, Debug, Default)]
pub struct Transcript(Option<(Kinds, Rc<RefCell<Questioned>>)>);

/// Each question the driver answered, with its answer alone, in its order.
pub type Questioned = Vec<(Question, Answers)>;

/// Whether a question is of a kind that a listener reads: the kinds it names.
pub type Kinds = fn(&Question) -> bool;

impl Transcript {
    /// Listens from now on to each question of the kinds `kinds` names.
    #[must_use]
    pub fn listening(kinds: Kinds) -> Self {
        Self(Some((kinds, Rc::default())))
    }

    /// Takes what was written since the last take, and listens on.
    #[must_use]
    pub fn take(&self) -> Questioned {
        self.0
            .as_ref()
            .map_or_else(Questioned::new, |(_, kept)| kept.take())
    }

    /// Keeps `question` and its answer in `answers`, where it listens to its kind.
    pub(super) fn keep(&self, question: &Question, answers: &Answers) {
        if let Some((kinds, kept)) = &self.0
            && kinds(question)
        {
            let mut alone = Answers::default();
            alone.fill(question, answers);
            kept.borrow_mut().push((question.clone(), alone));
        }
    }
}

/// Two spaces are the same whatever their transcripts hold: a transcript is no part of a space.
impl PartialEq for Transcript {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
