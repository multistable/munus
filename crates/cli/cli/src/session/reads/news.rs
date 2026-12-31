// SPDX-License-Identifier: Apache-2.0
//! What the read of a seat's news offers next: the read of the first item it printed, since an item
//! names an answer and does not say it; and, last, the cursor for the last item it printed, which
//! says that every one was shown. The page after these comes between the two (`paged::read_on`).
//!
//! The cursor's words say what must come first. Run before each item was read, it passes answers
//! that nobody read, and no later read of the news would name them.

use serde_json::Value;
use wire::{Item, NewsItem, NewsSeen, NextAction, Open, Text};

use super::cursor;
use crate::bound::ARGUMENT;
use crate::{Error, shell};

/// Why the read of the first item's message is offered.
const MESSAGE: &str = "Read the message that the first item names";

/// Why the read of the first item's task is offered.
const TASK: &str = "Read the task that the first item names";

/// Why the read of the first item's door is offered.
const DOOR: &str = "Read the door that the first item names";

/// Why the cursor for the last item is offered.
const SHOWN: &str = "Run this only after every item printed, here and on the pages before, was read: it reports them all as shown, so run sooner it passes answers that nobody read";

/// Returns the read of the first item of `news`, a seat's news as it is seen, where a read shows
/// what it names and its id is a word a line takes; none where the news holds no item.
///
/// # Errors
///
/// [`Error`] when the wire refuses the action, a fault of the program.
pub(super) fn first(news: Option<&Value>) -> Result<Vec<NextAction>, Error> {
    let items = printed(news);
    let Some((thing, id, why)) = items.first().and_then(named) else {
        return Ok(Vec::new());
    };
    offered(["read", thing, id.as_str()], id, why)
}

/// Returns the cursor that says `news`, a seat's news as it is seen, was shown through the last
/// item printed; none where the news holds no item.
///
/// # Errors
///
/// As [`first`].
pub(super) fn shown(news: Option<&Value>) -> Result<Vec<NextAction>, Error> {
    let items = printed(news);
    let Some(last) = items.last() else {
        return Ok(Vec::new());
    };
    let option = format!("--{}", cursor::NEWS);
    offered(
        [cursor::PATH, &option, last.mark.as_str()],
        &last.mark,
        SHOWN,
    )
}

/// Returns the items that `news` prints: none where it is no seat's news.
fn printed(news: Option<&Value>) -> Vec<NewsItem> {
    news.and_then(|news| serde_json::from_value::<NewsSeen>(news.clone()).ok())
        .map(|seen| seen.items)
        .unwrap_or_default()
}

/// Returns what reads what `item` names: the thing read, its id and why; none where no read shows
/// it, or where the item does not say what it is.
///
/// A joined message is read as a message, and a task that ended by the message that answered it, or
/// where none did, as the task; an ending that says no more is a gated act's or a plan's, and which
/// is not told. A hold that crosses one of the seat's is another's, which its holder alone reads.
fn named(item: &NewsItem) -> Option<(&'static str, &Text, &'static str)> {
    let Open::Known(word) = &item.word else {
        return None;
    };
    match word {
        Item::Joined => Some(("message", &item.fact, MESSAGE)),
        Item::Ending => match (&item.answer, &item.ending) {
            (Some(answer), _) => Some(("message", answer, MESSAGE)),
            (None, Some(_)) => Some(("task", &item.fact, TASK)),
            (None, None) => None,
        },
        Item::Aside | Item::Unanswered => Some(("task", &item.fact, TASK)),
        Item::Unreached => Some(("door", &item.fact, DOOR)),
        Item::Task
        | Item::Crossing
        | Item::Ask
        | Item::JudgedGate
        | Item::RecordBelowFloor
        | Item::Notice
        | _ => None,
    }
}

/// Returns the line of `words`, of which `given` is one that munus made, offered for `why`; none
/// where `given` is longer than a word of a line may be.
fn offered(words: [&str; 3], given: &Text, why: &str) -> Result<Vec<NextAction>, Error> {
    if given.as_str().chars().count() > ARGUMENT {
        return Ok(Vec::new());
    }
    Ok(vec![NextAction::new(
        Text::new(&shell::line(words))?,
        Text::new(why)?,
    )])
}
