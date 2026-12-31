// SPDX-License-Identifier: Apache-2.0
//! The page a read or a wait asks for: at most `first` items of each of its lists, and only those
//! after the place its `after` marks in each. A list is made whole, as for a reader that asks for
//! no page, and cut here.
//!
//! A `more` marks, for each list it cut, the place of the last item given: its place in the seat's
//! head, the count in its task's id, or, where a list is in the order its tasks were opened, when
//! that was (`kernel::project::seat::Opened`), in three numbers. It names no more than the lists it
//! cut, so that an answer read on from it holds none of another list. Before its places stands a
//! sum of the call and of what it is of, so that the `more` of another read is refused, and not
//! read as a place in this one's lists. An `after` is one of this read's where it is written, to
//! the byte, as the places read from it are.
//!
//! A wait on a seat is no list to read on from: what it gives is to be taken, and a task taken
//! leaves the list. So it cuts to the tasks opened first (`speak/reads/seat.rs`), and marks
//! nothing.

use kernel::shape::ledger::{Id, Name};
use wire::{First, Text, Thing};

use crate::machine::{Case, Failed, Refuses};

/// The call that asks for a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Call {
    /// A read.
    Read,
    /// A wait.
    Wait,
}

/// A list that a page cuts, by the letter a `more` marks it with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum List {
    /// A seat's `waiting`.
    Waiting,
    /// A seat's `held`.
    Held,
    /// A seat's `sent`.
    Sent,
    /// The `items` of a head, and of a seat's news.
    Items,
    /// The tasks a message opened, a wait's `seen`.
    Tasks,
}

impl List {
    /// Returns the letter a `more` marks it with.
    const fn letter(self) -> char {
        match self {
            Self::Waiting => 'w',
            Self::Held => 'h',
            Self::Sent => 's',
            Self::Items => 'i',
            Self::Tasks => 't',
        }
    }

    /// Returns how many numbers a place in it is.
    const fn numbers(self) -> usize {
        match self {
            Self::Sent => 3,
            Self::Waiting | Self::Held | Self::Items | Self::Tasks => 1,
        }
    }

    /// Returns the lists that the answer to `call` of `of` holds and a `more` of it may mark, in
    /// the order it marks them.
    const fn of(call: Call, of: &Thing) -> &'static [Self] {
        match (call, of) {
            (Call::Read, Thing::Seat(_)) => &[Self::Waiting, Self::Held, Self::Sent],
            (Call::Read, Thing::Head(_) | Thing::News(_)) => &[Self::Items],
            (Call::Wait, Thing::Message(_)) => &[Self::Tasks],
            _ => &[],
        }
    }
}

/// A place in a list: that of the last item a page gave of it, the first of its numbers counting
/// most.
type Place = (List, Vec<u64>);

/// The page that a read asks for, and where the lists it has cut stopped.
#[derive(Debug)]
pub(super) struct Page {
    /// The sum of the call and of what it is of.
    sum: u64,
    /// The most items of each list, where the read says.
    first: Option<usize>,
    /// The places its `after` marks, where it gives one.
    after: Option<Vec<Place>>,
    /// The places its lists were cut at.
    cut: Vec<Place>,
}

impl Page {
    /// Returns the page that `call`, of what `read` names, asks for.
    ///
    /// # Errors
    ///
    /// A refusal worded `malformed`, whose words name `after`, for an `after` that is no `more` of
    /// the same read.
    pub(super) fn of(call: Call, read: &wire::Read) -> Result<Self, Failed> {
        let said = serde_json::to_string(&(call == Call::Wait, &read.made_as, &read.of))
            .map_err(|error| Failed::Fault(format!("a read, written: {error}")))?;
        let sum = sum(&said);
        let after = (read.after.as_ref())
            .map(|after| {
                places(after.as_str(), List::of(call, &read.of))
                    .filter(|places| written(sum, places) == after.as_str())
                    .ok_or_else(|| {
                        let words = format!(
                            "`after` is the `more` that an earlier answer to the same read carried, and `{}` is none of this one's: ask again with no `after`",
                            after.as_str()
                        );
                        Failed::Refuses(Refuses::new(Case::Form, words).of(None))
                    })
            })
            .transpose()?;
        Ok(Self {
            sum,
            first: read.first.map(First::get).map(usize::from),
            after,
            cut: Vec::new(),
        })
    }

    /// Returns the most items of each list, where the read says.
    pub(super) const fn first(&self) -> Option<usize> {
        self.first
    }

    /// Returns those of `items`, the whole of `list` in its order, that the page holds: each with
    /// its place, which `items` rises by.
    pub(super) fn cut<T, const N: usize>(
        &mut self,
        list: List,
        items: Vec<([u64; N], T)>,
    ) -> Vec<T> {
        let after = (self.after.as_ref()).map(|places| {
            let marked = places.iter().find(|(marked, _)| *marked == list);
            marked.map(|(_, place)| place.as_slice())
        });
        let mut left: Vec<([u64; N], T)> = match after {
            None => items,
            Some(None) => Vec::new(),
            Some(Some(after)) => (items.into_iter())
                .filter(|(place, _)| place.as_slice() > after)
                .collect(),
        };
        if let Some(first) = self.first.filter(|first| left.len() > *first) {
            left.truncate(first);
            self.cut
                .extend(left.last().map(|(place, _)| (list, place.to_vec())));
        }
        left.into_iter().map(|(_, item)| item).collect()
    }

    /// Returns the `more` of the lists cut; none where none was.
    pub(super) fn more(&self) -> Result<Option<Text>, Failed> {
        if self.cut.is_empty() {
            return Ok(None);
        }
        (Text::new(&written(self.sum, &self.cut)).map(Some))
            .map_err(|error| Failed::Fault(format!("the `more` of a page: {error}")))
    }
}

/// Returns the count in the id of the task `task`, its place among the tasks of its message.
pub(super) fn count(task: &Id) -> Result<u64, Failed> {
    task.count_of(&Name("task".to_owned()))
        .ok_or_else(|| Failed::Fault(format!("a task's id `{}` holds no count", task.0)))
}

/// Returns the `more` that marks `places` in the lists of the read of the sum `sum`.
fn written(sum: u64, places: &[Place]) -> String {
    let places: Vec<String> = (places.iter())
        .map(|(list, place)| {
            let place: Vec<String> = place.iter().map(u64::to_string).collect();
            format!(".{}{}", list.letter(), place.join("-"))
        })
        .collect();
    format!("m{sum:016x}{}", places.concat())
}

/// Returns the places that `more` marks, each in one of `lists`; none where it is no `more`.
fn places(more: &str, lists: &[List]) -> Option<Vec<Place>> {
    let (_, places) = more.split_once('.')?;
    let mut left = lists.iter();
    (places.split('.'))
        .map(|place| {
            let list = left.find(|list| place.starts_with(list.letter()))?;
            let place = place.strip_prefix(list.letter())?;
            let place: Vec<u64> = (place.split('-'))
                .map(|number| number.parse().ok())
                .collect::<Option<_>>()?;
            (place.len() == list.numbers()).then_some((*list, place))
        })
        .collect()
}

/// Returns the sum of `said`: FNV-1a, of 64 bits, which tells one read from another where a text is
/// carried to the wrong one, and seals nothing: a `more` holds no secret, and lets its reader see
/// no item that a read with none does not.
pub(super) fn sum(said: &str) -> u64 {
    said.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
