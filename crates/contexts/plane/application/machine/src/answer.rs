// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions, each answered from the store's reads at the conversation's head, from
//! the anchor, or from the space's own value (§8.1, step 2). Each read pins its head
//! ([`Asking::pin`]). An answer the machine gives by construction is one no act or signal it
//! takes can change yet: nothing it takes revokes or offers. A question of a kind it
//! has not built is left unanswered, and said so.

mod doors;
mod holds;
pub(crate) mod planned;
mod reads;
mod rules;
mod turns;

use doors::Within;
use kernel::saying::{set, task};
use kernel::shape::act::Gated;
use kernel::shape::ask::{Answers, Kind, Question, kind};
use kernel::shape::ledger::{
    Bookmark, Digest, Fact, Grouped, Id, Measure, Name, Revision, Signal, Space, Time, Window,
};
use kernel::shape::rules::{Clause, Scope};
use kernel::shape::saying::Message;
use kernel::shape::seats::{Hold, Role, Seat};
use store::{Anchor, Beside, Ledger};
use wire::{Selection, Text};

use crate::converse::{Asking, Halt};
use crate::machine::{Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers `question` into `known`, and says whether it did: a question of a kind the machine
    /// has not built is left unanswered.
    ///
    /// # Errors
    ///
    /// [`Halt::Moved`] where a read finds another head than the one pinned; else a
    /// [`Halt::Failed`] where a call of the store fails, a held value does not read back, or the
    /// answer is one the machine has not built for this key.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of question, closed"
    )]
    pub(crate) async fn answer(
        &self,
        asking: &mut Asking<'_>,
        question: &Question,
        known: &mut Answers,
    ) -> Result<bool, Halt> {
        match question {
            Question::Principal(credential) => known.put::<kind::Principal>(
                credential.clone(),
                (asking.acting.clone(), asking.asserted.clone()),
            ),
            Question::Entry(key) => self.entry(asking, key, known).await?,
            Question::Owner(scope) => known.put::<kind::Owner>(scope.clone(), self.owner(scope)),
            Question::Chain(key) => self.chain(asking, key, known).await?,
            Question::Hold(id) => {
                self.by_id::<kind::Hold, _>(asking, id, known, as_hold)
                    .await?;
            }
            Question::Begun(region) => self.begun(asking, region, known).await?,
            Question::Sourced(id) => self.sourced(asking, id, known).await?,
            Question::Revoked(key) => known.put::<kind::Revoked>(key.clone(), false),
            Question::Digest(seats) => known.put::<kind::Digest>(seats.clone(), selected(seats)?),
            Question::Offered(key) => known.put::<kind::Offered>(key.clone(), false),
            Question::Holders(seat) => self.holders(asking, seat, known).await?,
            Question::Overlapping(region) => self.overlapping(asking, region, known).await?,
            Question::Held(seat) => self.held(asking, seat, known).await?,
            Question::Role(name) => self.role(asking, name, known).await?,
            Question::Rules(key) => self.rules(asking, key, known).await?,
            Question::Measure(key) => self.measure(asking, key, known).await?,
            Question::Without(key) => self.without(asking, key, known).await?,
            Question::Sum(key) => self.summed(asking, key, known).await?,
            Question::Task(id) => {
                self.by_id::<kind::Task, _>(asking, id, known, |fact| task::of(&fact).cloned())
                    .await?;
            }
            Question::Message(id) => {
                self.by_id::<kind::Message, _>(asking, id, known, as_message)
                    .await?;
            }
            Question::Set(id) => {
                self.by_id::<kind::Set, _>(asking, id, known, |fact| set::of(&fact).cloned())
                    .await?;
            }
            Question::Gated(id) => {
                self.by_id::<kind::Gated, _>(asking, id, known, as_gated)
                    .await?;
            }
            Question::Head(seat) => self.head(asking, seat, known).await?,
            Question::Copies(id) => self.copies(asking, id, known).await?,
            Question::Turn(key) => self.turn(asking, key, known).await?,
            Question::Shown(id) => self.shown(asking, id, known).await?,
            Question::OpenTurn(key) => self.open_turn(asking, key, known).await?,
            // Boxed, as every read passes here: a build that is not optimised reserves the stack of
            // each arm's future, whichever is asked.
            Question::Place(seat) => Box::pin(self.place(asking, seat, known)).await?,
            Question::Reported(task) => Box::pin(self.reported(asking, task, known)).await?,
            Question::Door(id) => self.door_value(asking, Signal::Door, id, known).await?,
            Question::Card(id) => self.door_value(asking, Signal::Card, id, known).await?,
            Question::Hands(id) => self.hands(asking, id, known).await?,
            Question::Keyed(key) => self.keyed(asking, key, known).await?,
            Question::Doors(()) => self.doors(asking, known).await?,
            Question::Under(region) => self.within(asking, Within::Under, region, known).await?,
            Question::Capped(region) => self.within(asking, Within::Capped, region, known).await?,
            Question::Owed(region) => self.within(asking, Within::Owed, region, known).await?,
            Question::Wakes(seat) => {
                let id = kernel::rules::wakes::key(seat);
                let kept = self.fact(asking, &id).await?.and_then(as_wakes);
                known.put::<kind::Wakes>(seat.clone(), kept);
            }
            Question::Waking(region) => self.waking(asking, region, known).await?,
            Question::Looked(address) => self.looked_at(asking, address, known).await?,
            Question::Signal(key) => self.last_value(asking, key, known).await?,
            Question::Worked(id) => self.worked(asking, id, known).await?,
            Question::Revision(()) => self.revision(asking, known).await?,
            Question::Due(at) | Question::RunOut(at) => self.due(asking, *at, known).await?,
            Question::Entries(id) => self.entries_under(asking, id, known).await?,
            Question::Made(key) => {
                let id = made(asking, &self.setting.space, key);
                known.put::<kind::Made>(key.clone(), id);
            }
            Question::Roles(()) | Question::Declarers(()) => self.roles(asking, known).await?,
            Question::PlanDigest(form) => planned::digest(form, known)?,
            Question::Plan(key) => self.plan(asking, key, known).await?,
            Question::Epochs(_)
            | Question::Authorization(_)
            | Question::Members(_)
            | Question::Grant(_)
            | Question::Waiting(_)
            | Question::Budget(_)
            | Question::Meter(_)
            | Question::Live(_)
            | Question::Nearest(_)
            | Question::Condition(_)
            | Question::Draw(_) => return Ok(false),
        }
        Ok(true)
    }

    /// The principal that holds a scope's `owner` seat: the space's owner, a value given at the
    /// machine's making, for the space it serves; none for another scope.
    fn owner(&self, scope: &Scope) -> Option<kernel::shape::parties::Principal> {
        (*scope == Scope::Space(self.setting.space.clone())).then(|| self.setting.owner.clone())
    }

    /// Answers a fact by its id, of the kind `K`, where the fact under the id is of that kind.
    async fn by_id<K: Kind<Key = Id, Value = Option<V>>, V>(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
        known: &mut Answers,
        of: fn(Fact) -> Option<V>,
    ) -> Result<(), Halt> {
        let found = self.fact(asking, id).await?.and_then(of);
        known.put::<K>(id.clone(), found);
        Ok(())
    }

    /// Answers one group of a measure over live facts at a time: the store's count, over the
    /// window of the measure's line where it counts over one (§1.4, §6.7).
    async fn measure(
        &self,
        asking: &mut Asking<'_>,
        key: &(Measure, Vec<Grouped>, Time),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (measure, group, now) = key;
        let count = self.counted(asking, measure, group, *now, None).await?;
        known.put::<kind::Measure>(key.clone(), count);
        Ok(())
    }

    /// Answers one group of a measure over live facts at a time with one gated act left out, as
    /// [`Machine::measure`] does.
    async fn without(
        &self,
        asking: &mut Asking<'_>,
        key: &(Measure, Vec<Grouped>, Time, Id),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (measure, group, now, besides) = key;
        let count = self
            .counted(asking, measure, group, *now, Some(besides))
            .await?;
        known.put::<kind::Without>(key.clone(), count);
        Ok(())
    }

    /// Answers one group of a measure over a window read at a time: what the space's steps appended
    /// to it in the window, as the store reads it (§1.4).
    async fn summed(
        &self,
        asking: &mut Asking<'_>,
        key: &(Measure, Vec<Grouped>, Window, Time),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (measure, group, window, now) = key;
        let summed = (self.store)
            .sum(&self.setting.space, measure, group, *window, *now)
            .await?;
        asking.pin(summed.era, summed.head)?;
        known.put::<kind::Sum>(key.clone(), summed.amounts);
        Ok(())
    }

    /// The store's count of one group of a measure over live facts at `now`, leaving out
    /// `without` where it names a fact.
    async fn counted(
        &self,
        asking: &mut Asking<'_>,
        measure: &Measure,
        group: &[Grouped],
        now: Time,
        without: Option<&Id>,
    ) -> Result<i64, Halt> {
        let window = self.window(asking, measure).await?;
        let counted = (self.store)
            .counted(&self.setting.space, (measure, group), window, now, without)
            .await?;
        asking.pin(counted.era, counted.head)?;
        i64::try_from(counted.count).map_err(|_| {
            Halt::fault(format!(
                "the count {} of `{}` is past 2^63",
                counted.count, measure.name.0
            ))
        })
    }

    /// Answers what has been served to a seat's head, in the order served (§4.6).
    async fn head(
        &self,
        asking: &mut Asking<'_>,
        seat: &kernel::shape::seats::Seat,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let head = self.store.served(&self.setting.space, seat).await?;
        asking.pin(head.era, head.head)?;
        known.put::<kind::Head>(seat.clone(), head.served);
        Ok(())
    }

    /// Answers how many holds have begun at a region, that exact region (§3.3).
    async fn begun(
        &self,
        asking: &mut Asking<'_>,
        region: &kernel::shape::seats::Region,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let begun = self.store.begun(&self.setting.space, region).await?;
        asking.pin(begun.era, begun.head)?;
        known.put::<kind::Begun>(region.clone(), begun.count);
        Ok(())
    }

    /// Answers when the work under a hold was last done, where it was (§3.2).
    async fn worked(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let work = self.store.worked(&self.setting.space, id).await?;
        asking.pin(work.era, work.head)?;
        known.put::<kind::Worked>(id.clone(), work.at);
        Ok(())
    }

    /// Answers when the last value of a signal came, for what it names (§1.3): a signal moves no
    /// revision, and its value is read beside the ledger, its bytes kept as read (`Stood`).
    async fn last_value(
        &self,
        asking: &mut Asking<'_>,
        key: &(kernel::shape::ledger::Signal, Id),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (signal, about) = key;
        let kept = self
            .store
            .signal(&self.setting.space, *signal, about)
            .await?;
        known.put::<kind::Signal>(key.clone(), kept.as_ref().map(|kept| kept.at));
        (asking.stood.values).insert(key.clone(), kept.map(|kept| kept.value));
        Ok(())
    }

    /// Answers the revision the answers are read at: the head pinned, which this pins where no
    /// read has; in a space with no entry, the anchor's generation of it at revision 0, or a stop
    /// as not built where the anchor holds none, since no generation is the store's to guess.
    async fn revision(&self, asking: &mut Asking<'_>, known: &mut Answers) -> Result<(), Halt> {
        let (_, head) = self.pinned(asking).await?;
        let at = if head.revision == Revision(0) {
            let Some(generation) = (asking.anchored.generations).get(&self.setting.space) else {
                return Err(Halt::Failed(Failed::NotBuilt(format!(
                    "the anchor holds no generation of the space `{}`, which has no entry",
                    self.setting.space.0.0
                ))));
            };
            Bookmark {
                generation: *generation,
                revision: Revision(0),
            }
        } else {
            head
        };
        known.put::<kind::Revision>((), at);
        Ok(())
    }
}

/// The id made for the `n`-th fact of the kind `word` that the act makes: the next past the
/// anchor's count of that kind in the space, as it stood when the conversation began; the most
/// `n` of each kind is kept, for the anchor to move past before the commit (§9, clause 3).
fn made(asking: &mut Asking<'_>, space: &Space, (word, n): &(Name, u32)) -> Id {
    let count = asking.count(space, word);
    let most = asking.handed.entry(word.clone()).or_default();
    *most = (*most).max(*n);
    Id::made(word, count.saturating_add(u64::from(*n)))
}

/// Answers the digest of the selection of `seats`, which the kernel compares and never makes: the
/// wire's, SHA-256 of the seats, each written `<role>/<key>`, in their order, under the key
/// `selection` (§4.7).
fn selected(seats: &[Seat]) -> Result<Digest, Halt> {
    let written: Result<Vec<Text>, _> = (seats.iter())
        .map(|seat| Text::new(&spelled(seat)))
        .collect();
    let digest = written
        .and_then(|seats| Selection::new(seats).digest())
        .map_err(|error| Halt::fault(format!("the digest of a selection: {error}")))?;
    Ok(Digest(digest.as_str().to_owned()))
}

/// Returns a seat written as the wire writes it, `<role>/<key>`.
pub(crate) fn spelled(seat: &Seat) -> String {
    format!("{}/{}", seat.role.0, seat.point.0)
}

/// Returns `value` as the wire's text.
///
/// # Errors
///
/// A fault, for a value the wire does not write as a text.
pub(crate) fn text(value: &str) -> Result<Text, Failed> {
    Text::new(value).map_err(|error| Failed::Fault(format!("a text `{value}`: {error}")))
}

/// Returns the wire's digest of `text` as a content: what the wire writes for a text that the
/// kernel holds where the wire would have written a content's digest, which the machine computes
/// from that text, as it is computable.
///
/// # Errors
///
/// A fault, where the wire gives the text no digest, which it does every text.
pub(crate) fn text_digest(text: &str) -> Result<wire::Digest<wire::Content>, Failed> {
    wire::Content::new(serde_json::Value::String(text.to_owned()))
        .digest()
        .map_err(|error| Failed::Fault(format!("the wire's digest of the text `{text}`: {error}")))
}

// jscpd:ignore-start: a projection of the closed sum of facts, matched in full as the workspace
// asks; the replayer's driver writes the same for its own state, and the kernel has none of these
/// The hold a fact is, where it is one.
pub(crate) fn as_hold(fact: Fact) -> Option<Hold> {
    match fact {
        Fact::Hold(hold) => Some(hold),
        Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The role a fact is, where it is one.
pub(crate) fn as_role(fact: Fact) -> Option<Role> {
    match fact {
        Fact::Role(role) => Some(role),
        Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The message a fact is, where it is one.
pub(crate) fn as_message(fact: Fact) -> Option<Message> {
    match fact {
        Fact::Message(message) => Some(message),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The gated act a fact is, where it is one.
fn as_gated(fact: Fact) -> Option<Gated> {
    match fact {
        Fact::Gated(gated) => Some(gated),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// What is owed of wakes at an address, where a fact is that.
pub(crate) fn as_wakes(fact: Fact) -> Option<kernel::shape::seats::wakes::Wakes> {
    match fact {
        Fact::Wakes(wakes) => Some(wakes),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_) => None,
    }
}

/// The clause a fact is, where it is one.
pub(crate) fn as_clause(fact: Fact) -> Option<Clause> {
    match fact {
        Fact::Clause(clause) => Some(clause),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}
// jscpd:ignore-end
