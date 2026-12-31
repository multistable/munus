// SPDX-License-Identifier: Apache-2.0
//! A seat's news, as the wire carries what is seen of it (`wire::NewsSeen`; §4.6, §13): what the
//! kernel's projection gives, what the seat's head was served past the position shown there but its
//! work, cut to the page the read asks for (`speak/reads/page.rs`), each item with its mark
//! (`speak/reads/mark.rs`).
//!
//! A joined message says the task it joined, and a task's ending how the task ended, between whom,
//! what was asked and which message answered it. Those are of the message and of the task, read
//! apart from the head, and only for the items the page holds: a message never changes, and neither
//! does a task that has ended, so what is read later is what stood when the head was. They are read
//! as facts, and not through the projection one by one: a seat is served only what it is a party
//! to, and a party always reads the envelope (§8.3), which holds each of them; that the reader
//! attends the seat, the projection of the news decided. Every other item is its word, its fact and
//! its mark alone, and so is an ending of what is no task: a gated act's, a plan's or a set's.
//!
//! So a read costs by the head it was ever served, as a read of the head does, and by the items of
//! its page.

use std::collections::BTreeMap;
use std::pin::Pin;

use kernel::project::{self, Seen as Shown};
use kernel::saying::{ending, task};
use kernel::shape::ask::Question;
use kernel::shape::ledger::{Fact, Id};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use kernel::shape::task::Task;
use kernel::shape::turn::{Cursor, Item as Word, Served as Given};
use store::{Anchor, Beside, Followers, Ledger};
use wire::{NewsItem, NewsSeen, Open};

use super::page::{List, Page};
use super::{Reading, given, mark};
use crate::converse::{AGAIN, Asking, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::project::PIECE;
use crate::speak::message::{seat_of, spelled, text};

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Returns the page that `page` asks for of the news of `seat`, which `reading` reads, made by
    /// `acting`, each item in the wire's words; none where it may not see the seat: it does not
    /// attend it.
    ///
    /// It is boxed here, and not awaited by value where it is called, since every read passes there
    /// and a build that is not optimised reserves the stack of each future a function awaits,
    /// whichever it comes to.
    ///
    /// # Errors
    ///
    /// As a read of the seat; a fault, for a read that shows no news, for an id that is no text,
    /// and for a task completed by an answer that no message of it is; and the store's error, where
    /// a call fails, its `unavailable` where the head moves under 64 reads in a row.
    pub(super) fn news_seen<'a>(
        &'a self,
        acting: &'a Principal,
        reading: &'a Reading,
        seat: &'a Seat,
        page: &'a mut Page,
    ) -> Pin<Box<impl Future<Output = Result<Option<NewsSeen>, Failed>> + 'a>> {
        Box::pin(async move {
            let news = match self.sight(acting, reading).await {
                Ok((Shown::News(news), _)) => news,
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(None),
                Ok(_) => {
                    let words = "a read of a seat's news showed none".to_owned();
                    return Err(Failed::Fault(words));
                }
                Err(failed) => return Err(failed),
            };
            let placed = (news.into_iter())
                .map(|(at, served)| ([at.position.0], (at, served)))
                .collect();
            let held = page.cut(List::Items, placed);
            let mut items = Vec::with_capacity(held.len());
            for piece in held.chunks(PIECE) {
                items.extend(self.told_of(acting, seat, piece).await?);
            }
            let mut seen = NewsSeen::new(items);
            seen.more = page.more()?;
            Ok(Some(seen))
        })
    }

    /// Returns each item of `piece`, of the news of `seat`, in the wire's words, read at one head,
    /// and again where the head moves under it.
    async fn told_of(
        &self,
        acting: &Principal,
        seat: &Seat,
        piece: &[(Cursor, Given)],
    ) -> Result<Vec<NewsItem>, Failed> {
        for _ in 0..AGAIN {
            match self.told_at_one_head(acting, seat, piece).await {
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
                Ok(items) => return Ok(items),
            }
        }
        Err(overtaken())
    }

    /// Returns what [`Machine::told_of`] returns, read at one head: what the items name in one read
    /// of the store, and the answers that ended tasks among them in one more.
    async fn told_at_one_head(
        &self,
        acting: &Principal,
        seat: &Seat,
        piece: &[(Cursor, Given)],
    ) -> Result<Vec<NewsItem>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let named = (piece.iter())
            .filter(|(_, served)| matches!(served.word, Word::Joined | Word::Ending))
            .map(|(_, served)| Question::Task(served.fact.clone()));
        self.gathered(&mut asking, named.collect()).await?;
        let mut facts = BTreeMap::new();
        for (_, served) in piece {
            if let Some(fact) = self.fact(&mut asking, &served.fact).await? {
                facts.insert(&served.fact, fact);
            }
        }
        let answers = (facts.values())
            .filter_map(task::of)
            .filter_map(|ended| ending::answered_among(ended).last())
            .map(|answer| Question::Message(answer.clone()));
        self.gathered(&mut asking, answers.collect()).await?;
        let mut items = Vec::with_capacity(piece.len());
        for (at, served) in piece {
            let mark = text(&mark::written(seat, *at))?;
            let mut item = NewsItem::new(given(served)?, mark);
            match served.word {
                Word::Joined => {
                    if let Some(Fact::Message(message)) = facts.get(&served.fact) {
                        item.about = (message.envelope.about.as_ref())
                            .map(|about| text(&about.fact.0))
                            .transpose()?;
                    }
                }
                Word::Ending => {
                    if let Some(Fact::Task(ended)) = facts.get(&served.fact) {
                        self.ended_as(&mut asking, ended, &mut item).await?;
                    }
                }
                Word::Task
                | Word::Crossing
                | Word::Aside
                | Word::Unreached
                | Word::Ask
                | Word::JudgedGate
                | Word::Unanswered
                | Word::RecordBelowFloor
                | Word::Notice => {}
            }
            items.push(item);
        }
        Ok(items)
    }

    /// Reads together what `questions` ask by id.
    async fn gathered(
        &self,
        asking: &mut Asking<'_>,
        questions: Vec<Question>,
    ) -> Result<(), Halt> {
        self.gather(asking, &questions.iter().collect::<Vec<_>>())
            .await
    }

    /// Says on `item` what `found` is, where it has ended: between whom, how it ended, its first
    /// message and the message that answered it, where one did.
    async fn ended_as(
        &self,
        asking: &mut Asking<'_>,
        found: &Task,
        item: &mut NewsItem,
    ) -> Result<(), Halt> {
        let Task::Closed(closed) = found else {
            return Ok(());
        };
        let (ending, detail) = super::ended(closed.ending);
        item.from = seat_of(task::sender(task::envelope(found)))?;
        item.to = Some(text(&spelled(task::to(found)))?);
        item.ending = Some(Open::Known(ending));
        item.detail = detail.map(Open::Known);
        item.message = Some(text(&task::message(found).0)?);
        let among: &[Id] = ending::answered_among(found);
        if !among.is_empty() {
            let answer = self.answer_in(asking, found, among).await?;
            item.answer = Some(text(&answer.0)?);
        }
        Ok(())
    }
}
