// SPDX-License-Identifier: Apache-2.0
//! A verdict spelled as one step (§8.1, step 6): its entries in the order of their revisions, the
//! act's content kept apart with its own entry; each fact with its bytes and the kernel's keys of
//! it, made where its id is one the conversation handed as made (`Made`, §9, clause 3), so that
//! the store refuses it where the id already names a fact, and moved otherwise; what it appends
//! to each measure; what it serves; the work it is; the turns it opens, moves
//! or ends, each spelled with what the store finds it by and over the turn read under its key; and
//! the signals it rests on, by the time of each the kernel names and by the bytes of each cursor
//! and each heartbeat the conversation read. And what the anchor moves past before the step is committed: each count of made ids past
//! the ids the conversation handed, and the space's highest revision issued past the step's last
//! (§1.1; §9, clause 3).

use kernel::ledger::keys::{self, With};
use kernel::saying::{task, turn};
use kernel::seats::{read, region};
use kernel::shape::ask::{Answers, Verdict, kind};
use kernel::shape::ledger::{Bookmark, Entry, Fact, Id, Name, Revision, Signal};
use kernel::shape::saying::Message;
use kernel::shape::seats::Role;
use kernel::shape::turn::Turn;
use store::{
    Advance, Anchor, Appended, Beside, Commit, Count, Error, Guard, Ledger, Recorded, Step,
    TurnOver, ValueOver,
};

use crate::answer::{as_message, as_role};
use crate::converse::{Asking, Halt, Stood};
use crate::machine::{Failed, Machine};
use crate::spell::{self, NotSpelled};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// The step that commits `verdict`, read at the conversation's era and head.
    ///
    /// # Errors
    ///
    /// Not built, where the verdict carries a budget, which the step cannot hold yet, or a fact of
    /// a kind the machine does not spell; and as a read of a role or a message a fact's keys need
    /// does.
    pub(super) async fn step(
        &self,
        verdict: &Verdict,
        asking: &mut Asking<'_>,
        known: &Answers,
        content: &[u8],
    ) -> Result<Step, Halt> {
        if !verdict.budgets.is_empty() {
            return Err(not_built(
                "the machine commits no verdict that carries a budget",
            ));
        }
        let mut step = self.framed(&verdict.facts, asking, known).await?;
        step.signals = (verdict.signals.iter())
            .map(|(signal, about, at)| Guard {
                signal: *signal,
                about: about.clone(),
                at: *at,
            })
            .collect();
        step.entries = entries(verdict, content);
        step.measures = (verdict.measures.iter())
            .map(|appended| Appended {
                measure: appended.measure.clone(),
                group: appended.group.clone(),
                amount: appended.amount,
            })
            .collect();
        step.heads.clone_from(&verdict.heads);
        step.worked.clone_from(&verdict.worked);
        step.turns = (verdict.turns.iter())
            .map(|turned| over(turned, &asking.stood))
            .collect();
        step.values = rests(known, &asking.stood);
        step.facts
            .extend(spell::door::rows(&verdict.doors, &verdict.ended));
        Ok(step)
    }

    /// Lands `step`, which the conversation `asking` decided: the anchor moves past what it made,
    /// then the step is committed, and the head after it is answered.
    ///
    /// # Errors
    ///
    /// [`Halt::Moved`] where another writer moved the anchor past this decision, the head moved, or
    /// the store refuses the step as behind in time; unsure, where the commit was made and not
    /// answered; and the store's or the anchor's error.
    pub(crate) async fn landing(&self, asking: &Asking<'_>, step: Step) -> Result<Bookmark, Halt> {
        match self.anchor.advance(self.advance(asking, &step)).await {
            Ok(_) => {}
            // Another writer moved the anchor past what this decision would: its step landed or
            // is landing, so the head has moved, or will, under this decision.
            Err(Error::AdvanceBehind) => return Err(Halt::Moved),
            Err(error) => return Err(error.into()),
        }
        match self.store.commit(step).await {
            Ok(Commit::Landed(at)) => {
                self.nudger.nudge(&self.setting.space);
                Ok(at)
            }
            // A commit refused as behind in time is moved too: the store's time never runs back,
            // so an entry later than this decision's time was landed by another writer, before
            // the first read pinned the head after it.
            Ok(Commit::Moved(_)) | Err(Error::TimeBehind) => Err(Halt::Moved),
            Err(error) => Err(Halt::unwritten(error)),
        }
    }

    /// The step that makes or moves `facts`, each spelled with the kernel's keys of it, read at
    /// the conversation's era and head, and nothing else yet.
    ///
    /// # Errors
    ///
    /// As [`Machine::spelled`], and as the read that pins the head.
    pub(crate) async fn framed(
        &self,
        facts: &[Fact],
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Step, Halt> {
        let facts = self.spelled(facts, asking, known).await?;
        let (era, expected) = self.pinned(asking).await?;
        Ok(Step {
            space: self.setting.space.clone(),
            era,
            expected,
            signals: Vec::new(),
            entries: Vec::new(),
            facts,
            measures: Vec::new(),
            heads: Vec::new(),
            worked: None,
            turns: Vec::new(),
            values: Vec::new(),
        })
    }

    /// Each of `facts`, which one step makes or moves, spelled with the kernel's keys of it: made
    /// where its id is one the conversation handed as made, moved otherwise.
    ///
    /// # Errors
    ///
    /// Not built, where a fact is of a kind the machine does not spell; and as a read of a role or
    /// a message a fact's keys need does.
    async fn spelled(
        &self,
        facts: &[Fact],
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Vec<store::Fact>, Halt> {
        let mut spelled = Vec::new();
        for fact in facts {
            let with = self.with(fact, facts, asking, known).await?;
            let keys = keys::of(
                fact,
                &With {
                    role: with.role.as_ref(),
                    message: with.message.as_ref(),
                },
            );
            let spelled_fact = spell::fact(fact, keys).map_err(|NotSpelled(kind)| {
                not_built(&format!("the machine spells no fact of the kind `{kind}`"))
            })?;
            spelled.push(store::Fact {
                made: known.made.values().any(|made| *made == spelled_fact.id),
                ..spelled_fact
            });
        }
        Ok(spelled)
    }

    /// What a fact's keys read besides the fact: for a hold, its role; for a task that does not
    /// keep what its message said, kept before tasks kept it, its message; a task that keeps it
    /// reads nothing more. Each is the step's own where the step makes or moves it (`made`), else
    /// the one the kernel was answered, else the store's.
    async fn with(
        &self,
        fact: &Fact,
        made: &[Fact],
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Alongside, Halt> {
        match fact {
            Fact::Hold(hold) => {
                let (_, name) = region::of(read::held(hold).1);
                let role = match made.iter().find_map(|made| named_role(made, name)) {
                    Some(role) => Some(role),
                    None => match known.get::<kind::Role>(name) {
                        Some(role) => role.clone(),
                        None => (self.fact(asking, &spell::role(name)).await?).and_then(as_role),
                    },
                };
                Ok(Alongside {
                    role,
                    message: None,
                })
            }
            Fact::Task(found) if task::history(found).said.is_some() => Ok(Alongside {
                role: None,
                message: None,
            }),
            Fact::Task(found) => {
                let id = task::message(found);
                let message = match made.iter().find_map(|made| message_of(made, id)) {
                    Some(message) => Some(message),
                    None => match known.get::<kind::Message>(id) {
                        Some(message) => message.clone(),
                        None => (self.fact(asking, id).await?).and_then(as_message),
                    },
                };
                Ok(Alongside {
                    role: None,
                    message,
                })
            }
            // jscpd:ignore-start: the closed sum of facts, matched in full so that a kind added
            // later stops the build here
            Fact::Role(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_) => Ok(Alongside {
                role: None,
                message: None,
            }),
            // jscpd:ignore-end
        }
    }

    /// What the anchor moves past before `step` is committed: each count of made ids the
    /// conversation handed past, and the space's highest revision issued, where either moves.
    pub(crate) fn advance(&self, asking: &Asking<'_>, step: &Step) -> Advance {
        let space = &self.setting.space;
        let counts = (asking.handed.iter())
            .filter_map(|(word, most)| {
                let stands = asking.count(space, word);
                let next = stands.saturating_add(u64::from(*most));
                (next > stands).then(|| Count {
                    space: space.clone(),
                    kind: word.clone(),
                    next,
                })
            })
            .collect();
        let stands = asking
            .anchored
            .issued
            .get(space)
            .copied()
            .unwrap_or(Revision(0));
        let issued = (step.entries.last())
            .map(|last| last.at.revision)
            .filter(|last| *last > stands)
            .map(|last| (space.clone(), last))
            .into_iter()
            .collect();
        Advance {
            era: None,
            generations: Vec::new(),
            counts,
            issued,
        }
    }
}

/// A turn written as `turned`, over the bytes of the turn the conversation read under its key, or
/// none where none stood.
pub(crate) fn over(turned: &Turn, stood: &Stood) -> TurnOver {
    TurnOver {
        turn: spell::turn(turned),
        read: stood.turns.get(&turn::key(turned)).cloned().flatten(),
    }
}

/// Each signal's last value the decision was answered, as the values a step rests on, by the bytes
/// the conversation read, or none where none was kept: each cursor shown through, and each heartbeat
/// about a hold. So a cursor or a heartbeat kept between the reads and the commit moves the step,
/// and it is decided again: a pass never lapses a hold that a heartbeat kept meanwhile renewed.
pub(crate) fn rests(known: &Answers, stood: &Stood) -> Vec<ValueOver> {
    let cursors = (known.cursor.keys())
        .map(|(registration, seat)| (Signal::Cursor, spell::cursor(registration, seat)));
    let beats = (known.signal.keys())
        .filter(|(signal, _)| *signal == Signal::Heartbeat)
        .cloned();
    (cursors.chain(beats))
        .map(|value| {
            let read = stood.values.get(&value).cloned().flatten();
            let (signal, about) = value;
            ValueOver {
                signal,
                about,
                read,
            }
        })
        .collect()
}

/// What a fact's keys read besides it, owned.
struct Alongside {
    /// The role of a hold.
    role: Option<Role>,
    /// The message of a task.
    message: Option<Message>,
}

/// The entries of a verdict, in the order of their revisions, each with its bytes: the act's own
/// with its content, the others with none.
fn entries(verdict: &Verdict, content: &[u8]) -> Vec<Recorded> {
    let before = verdict.due.iter().chain(verdict.landed.iter());
    let mut entries: Vec<Recorded> = before.map(|entry| recorded(entry, &[])).collect();
    entries.extend(verdict.act.iter().map(|entry| recorded(entry, content)));
    entries.extend(verdict.follows.iter().map(|entry| recorded(entry, &[])));
    entries
}

/// `entry` as the store records it, spelled, with `content`.
pub(crate) fn recorded(entry: &Entry, content: &[u8]) -> Recorded {
    Recorded {
        at: Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        },
        time: entry.time,
        author: entry.author.clone(),
        id: entry.id.clone(),
        written: spell::entry(entry),
        content: content.to_vec(),
    }
}

/// The role a fact is, where it is the role `name`.
fn named_role(fact: &Fact, name: &Name) -> Option<Role> {
    as_role(fact.clone()).filter(|role| role.name == *name)
}

/// The message a fact is, where it is the message `id`.
fn message_of(fact: &Fact, id: &Id) -> Option<Message> {
    as_message(fact.clone()).filter(|message| message.id == *id)
}

/// The halt of a step the machine cannot hold yet, in `words`.
pub(crate) fn not_built(words: &str) -> Halt {
    Halt::Failed(Failed::NotBuilt(words.to_owned()))
}
