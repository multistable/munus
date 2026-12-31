// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a seat's news: what its head was served past the position shown at the
//! seat, but the work there, each item with its mark.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Detail, Ending, Item, Open, Served, Text, expect};

/// What a reader sees of a seat's news (§4.6; §13, the read `{news}`).
///
/// A seat's work is not in it: a read of the seat gives the tasks that wait
/// there and those it holds. A read moves nothing, so what stands here stands
/// in the next read too, until a cursor for what came back
/// ([`News`](crate::News)) gives back the mark of the last item shown.
///
/// # Examples
///
/// ```
/// use munus_wire::{Item, NewsItem, NewsSeen, Served, Text};
///
/// let mut joined = NewsItem::new(Served::new(Item::Joined, Text::new("m2")?), Text::new("n1")?);
/// joined.about = Some(Text::new("t1")?);
/// let seen = NewsSeen::new(vec![joined]);
/// let line = serde_json::to_string(&seen)?;
/// assert_eq!(line, r#"{"items":[{"word":"joined","fact":"m2","about":"t1","mark":"n1"}]}"#);
/// assert_eq!(serde_json::from_str::<NewsSeen>(&line)?, seen);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct NewsSeen {
    /// What stands on the seat's head past the position shown at the seat, in the order served, but
    /// the work there (its tasks, an ask, a judged gate); or the page of it that the read's `first`
    /// and `after` ask for. Empty where nothing does (§4.6).
    pub items: Vec<NewsItem>,
    /// Where `first` cut a list of this answer, an opaque text that marks where each list it cut
    /// stopped: read again with it as `after` for the items after it. Left out where no list was
    /// cut, and in a wait on a seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub more: Option<Text>,
}

/// How a seat's news seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "NewsSeen")]
struct NewsSeenFields {
    /// What stands past the position shown, from a list.
    #[serde(deserialize_with = "expect::list")]
    items: Vec<NewsItem>,
    /// Where the list stopped, where it was cut.
    #[serde(default, deserialize_with = "expect::present")]
    more: Option<Text>,
}

expect::own_object!(NewsSeen, fields NewsSeenFields, "a seat's news seen, which is a JSON object");

impl NewsSeen {
    /// Returns what is seen of the news of a seat, `items`, in the order served.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::NewsSeen::new(Vec::new()).items.is_empty());
    /// ```
    #[must_use]
    pub const fn new(items: Vec<NewsItem>) -> Self {
        Self { items, more: None }
    }
}

/// One item of a seat's news: its `word`, its `fact` and its `mark`; for a joined message, `about`,
/// the task it joined; for a task's ending, `from` and `to`, `ending`, `detail` where it has one,
/// `message`, the task's first, and `answer` where one ended it (§4.6; §13, the read `{news}`).
///
/// Anything else a head holds has its word, its fact and its mark alone: a
/// task set aside, a question whose time to reply ran out, the end of a gated
/// act, and the rest.
///
/// # Examples
///
/// ```
/// use munus_wire::{Item, NewsItem, Open};
///
/// let line =
/// r#"{"word":"ending","fact":"t1","from":"agent/ana","to":"agent/bo","ending":"refused","message":"m1","mark":"n2"}"#;
/// let item: NewsItem = serde_json::from_str(line)?; assert_eq!(item.word,
/// Open::Known(Item::Ending)); assert!(item.detail.is_none() && item.answer.is_none());
/// assert_eq!(serde_json::to_string(&item)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct NewsItem {
    /// The word it was served under.
    pub word: Open<Item>,
    /// The fact served, by its id.
    pub fact: Text,
    /// For a joined message, the task it joined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub about: Option<Text>,
    /// For a task's ending, the seat that sent the task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub from: Option<Text>,
    /// For a task's ending, the seat the task was addressed to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub to: Option<Text>,
    /// For a task's ending, how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Ending>")]
    pub ending: Option<Open<Ending>>,
    /// For a task's ending, the detail of how it ended, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<Detail>")]
    pub detail: Option<Open<Detail>>,
    /// For a task's ending, the task's first message, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub message: Option<Text>,
    /// For a task's ending, the message that ended it, by its id, where an answer did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub answer: Option<Text>,
    /// An opaque text that marks how far the seat was shown once this item was. Give it back as it
    /// came, for this seat alone; after a restore it is refused.
    pub mark: Text,
}

/// How an item of a seat's news' fields are read.
#[derive(Deserialize)]
#[serde(remote = "NewsItem")]
struct NewsItemFields {
    /// The word it was served under.
    word: Open<Item>,
    /// The fact served.
    fact: Text,
    /// The task a joined message joined.
    #[serde(default, deserialize_with = "expect::present")]
    about: Option<Text>,
    /// The seat that sent an ended task.
    #[serde(default, deserialize_with = "expect::present")]
    from: Option<Text>,
    /// The seat an ended task was addressed to.
    #[serde(default, deserialize_with = "expect::present")]
    to: Option<Text>,
    /// How an ended task ended.
    #[serde(default, deserialize_with = "expect::present")]
    ending: Option<Open<Ending>>,
    /// The detail of how it ended, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    detail: Option<Open<Detail>>,
    /// An ended task's first message.
    #[serde(default, deserialize_with = "expect::present")]
    message: Option<Text>,
    /// The message that ended it, where an answer did.
    #[serde(default, deserialize_with = "expect::present")]
    answer: Option<Text>,
    /// Its mark.
    mark: Text,
}

expect::own_object!(NewsItem, fields NewsItemFields, "an item of a seat's news, which is a JSON object");

impl NewsItem {
    /// Returns the item that `served`, what the seat's head was served, is, whose mark is `mark`,
    /// and nothing more of it; a caller sets each other field it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Item, NewsItem, Served, Text};
    ///
    /// let item = NewsItem::new(Served::new(Item::Aside, Text::new("t1")?), Text::new("n1")?);
    /// assert_eq!((item.fact.as_str(), item.mark.as_str()), ("t1", "n1"));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn new(served: Served, mark: Text) -> Self {
        Self {
            word: served.word,
            fact: served.fact,
            about: None,
            from: None,
            to: None,
            ending: None,
            detail: None,
            message: None,
            answer: None,
            mark,
        }
    }
}
