// SPDX-License-Identifier: Apache-2.0
//! A signal heard through the store (§1.3): the store's time, a conversation with the kernel's
//! decider of the signal, all at one head, and what it heard kept beside the ledger and then what
//! followed on its way committed as one step. A signal takes no revision (§9, clause 7): its place
//! in the order is the revision its decider read at, and what the plane keeps of it is never in a
//! step but for a pull's turn, which the step of what followed it carries where anything did. The
//! machine decides nothing: what is kept, and what followed, are the kernel's.
//!
//! What the plane keeps of a pull is its turn, which the store keeps over the turn the decider
//! was answered (`store::Beside::pull`): where a step or another pull moved it since, nothing is
//! kept and the pull is decided again from the time, as an act on a moved head is. So a pull
//! answered `ok` has its turn kept, and one whose keep was lost, decided again, finds the turn it
//! kept and fetches nothing twice. What follows on a pull's way is the plane's `set aside` of each
//! task it names that has met the line of showings (§4.5), and then its turn is written in that
//! step, over the turn its decider was answered, and not kept apart: the turn and the set-asides
//! land together or not at all, so that a pull decided again, after a step on a task it named moved
//! the head, never answers that it fetched nothing beside a turn that says it fetched the others.
//! What it keeps of a cursor shown through
//! is its position, the signal's last value under a key of the machine's spelling
//! (`spell::cursor`), with the place in
//! the order its decider read at, over the position it found kept (`store::Beside::keep_over`), so
//! that two cursors at once never move it back; a cursor behind the one kept, as a session that
//! takes over from another reports, leaves it where it is, and the position answered is the one
//! kept, the furthest as the kernel computes it (`turn::furthest`). What it keeps of a heartbeat is when it came, spelled (`spell::beat`), and when the
//! hold it names next falls due with it, the kernel's whole next due time, under the hold's id at
//! the place in the order its decider read the hold at, over the heartbeat it found kept, as a
//! cursor is. The store keeps it only where no step moved the hold since that place, so a heartbeat
//! made again after its answer was lost is the one renewal, and one decided before a step that
//! moved its hold, work under it or its end, is decided again: it renews from the store's time, or
//! keeps nothing of a hold that has ended, and is never answered as kept beside it. Two heartbeats
//! at once never move the hold's time back, since one kept over a heartbeat kept since, or found behind the one kept, is decided again
//! from the store's time, which never runs back. What it keeps of a door and of a card is the
//! value, spelled (`spell::door`), under the registration's id, over the value it found kept, as a
//! cursor's is, and the courier's loop is nudged in process, as a step that lands nudges it, so
//! that what the door made due is rung at once. Where another value stood, or none, the head
//! is read once this one is kept, and where a step has landed since the decider's reads the signal
//! is decided again: a step decided from what stood, as a send that found no door, landed before
//! this one was kept, or is itself decided again (`admit::step::rests`), so that what it left is
//! found by the second decision. A refusal is answered and not counted: the kernel names no author
//! of a signal.

use kernel::saying::turn;
use kernel::shape::ask::{Answers, Decider, Heard};
use kernel::shape::ledger::{Id, Signal, Signalled};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use kernel::shape::turn::Head;
use store::{Anchor, Beside, By, Keep, Ledger};

use crate::admit::step::{over, recorded};
use crate::converse::{AGAIN, Asking, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine, Writing};
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Hears the signal `happened`, made by `acting`, through the kernel's decider `D`: what the
    /// plane keeps of it is kept beside the ledger, and what followed on its way is then committed
    /// as one step; the kernel's `Heard` is answered, kept or refused.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only what
    /// the machine has not built; a fault, where its answers do not fit together; the store's
    /// error, where a call fails, and its `unavailable` where what it rests on moves under 64
    /// decisions in a row; and unsure, where a keep or a commit was made and not answered. Where the
    /// read that follows the keep of a door or a card fails, it is the store's error though the door
    /// or the card is kept, and the same call made again finds what is owed.
    pub async fn signal<D: Decider<Output = Heard>>(
        &self,
        acting: &Principal,
        happened: &D::Happened,
    ) -> Result<Heard, Failed> {
        for _ in 0..AGAIN {
            let writing = self.writing().await;
            let kept = match self.decided::<D>(acting, happened).await {
                Ok(decided) => self.keep_decided(&writing, decided).await,
                Err(halt) => Err(halt),
            };
            if let Some(heard) = settled(kept)? {
                return Ok(heard);
            }
        }
        Err(overtaken())
    }

    /// Decides the signal once, from the store's time, and keeps nothing of it: a caller that
    /// answers in other words looks at what would be kept, and at the head the decision was made
    /// at, before it keeps it ([`Machine::keep_decided`]).
    pub(crate) async fn decided<'a, D: Decider<Output = Heard>>(
        &self,
        acting: &'a Principal,
        happened: &D::Happened,
    ) -> Result<Decided<'a>, Halt> {
        let now = self.store.time().await?;
        match self
            .converse::<D>(happened, acting, &UNASSERTED, now)
            .await?
        {
            Conversed::Gave {
                output: heard,
                asking,
                known,
            } => Ok(Decided {
                heard,
                asking: *asking,
                known,
            }),
            Conversed::Stopped(stopped) => Err(Halt::Failed(stopped)),
        }
    }

    /// Keeps what was heard of a signal decided, then commits what followed on its way, and gives
    /// what was heard, a cursor at the position the plane holds after it.
    pub(crate) async fn keep_decided(
        &self,
        writing: &Writing<'_>,
        decided: Decided<'_>,
    ) -> Result<Heard, Halt> {
        let Decided {
            mut heard,
            mut asking,
            known,
        } = decided;
        self.keep(&mut heard, &mut asking).await?;
        self.follow(writing, &heard, &mut asking, &known).await?;
        Ok(heard)
    }

    /// Keeps a card decided as [`Machine::keep_decided`] does, beside `says`, what it says its
    /// address is for, where it says any: in the one value its signal keeps, so that neither
    /// stands without the other.
    pub(crate) async fn keep_card(
        &self,
        writing: &Writing<'_>,
        decided: Decided<'_>,
        says: Option<&str>,
    ) -> Result<Heard, Halt> {
        let (
            Some(says),
            Ok(Some(Signalled::Card {
                registration,
                card,
                addresses,
                kept,
            })),
        ) = (says, &decided.heard.kept)
        else {
            return self.keep_decided(writing, decided).await;
        };
        let (about, kept) = ((Signal::Card, registration), *kept);
        let value = spell::door::carded(card, says);
        let mut asking = decided.asking;
        self.keep_said(&mut asking, about, kept, value).await?;
        self.keep_looked(&mut asking, addresses).await?;
        self.follow(writing, &decided.heard, &mut asking, &decided.known)
            .await?;
        Ok(decided.heard)
    }

    /// Keeps what the plane kept of the signal, where it kept anything: a pull's turn, over the
    /// turn its decider was answered under that key, where nothing followed on its way, a
    /// heartbeat's time, or a cursor's position, which is then the one the plane holds.
    async fn keep(&self, heard: &mut Heard, asking: &mut Asking<'_>) -> Result<(), Halt> {
        let followed = !heard.due.is_empty();
        let Ok(Some(signalled)) = &mut heard.kept else {
            return Ok(());
        };
        let pulled = match signalled {
            Signalled::Pull {
                registration: _,
                turn: pulled,
                kept: _,
            } => pulled,
            Signalled::Heartbeat { hold, kept } => {
                return self.keep_beat(asking, hold, *kept).await;
            }
            Signalled::Cursor {
                registration,
                seat,
                position,
                kept,
            } => {
                *position = self
                    .keep_cursor(asking, (registration, seat), *position, *kept)
                    .await?;
                return Ok(());
            }
            Signalled::Door {
                door,
                wakes,
                addresses,
                hands,
                kept,
            } => {
                let value = spell::door::door(door);
                let row = spell::door::hands_key(&door.registration);
                let falls =
                    (wakes.iter().map(|(task, at)| (task, *at))).chain(hands.map(|at| (&row, at)));
                for (about, at) in falls {
                    let moved = kernel::shape::ledger::Kept {
                        at: kept.at,
                        due: Some(at),
                    };
                    self.keep_door(asking, (Signal::Door, about), moved, value.clone())
                        .await?;
                }
                self.keep_said(asking, (Signal::Door, &door.registration), *kept, value)
                    .await?;
                self.keep_looked(asking, addresses).await?;
                // What waits under the door is due once it is kept: the courier's loop is woken in
                // process, as a step that lands wakes it, so that it rings at once.
                self.nudger.nudge(&self.setting.space);
                return Ok(());
            }
            Signalled::Card {
                registration,
                card,
                addresses,
                kept,
            } => {
                let value = spell::door::card(card);
                self.keep_said(asking, (Signal::Card, registration), *kept, value)
                    .await?;
                return self.keep_looked(asking, addresses).await;
            }
        };
        if followed {
            return Ok(());
        }
        let over = over(pulled, &asking.stood);
        let kept = (self.store)
            .pull(&self.setting.space, over.turn, over.read.as_deref())
            .await;
        moved(kept)
    }

    /// Keeps a heartbeat about the hold `hold`: when it came, and when the hold next falls due with
    /// it, at the place in the order the conversation read the hold at, over the heartbeat it found
    /// kept (§1.3, §3.2). One behind the heartbeat kept, kept over one another heartbeat moved, or
    /// kept over a hold a step moved since, is decided again.
    async fn keep_beat(
        &self,
        asking: &mut Asking<'_>,
        hold: &Id,
        kept: kernel::shape::ledger::Kept,
    ) -> Result<(), Halt> {
        let space = &self.setting.space;
        let standing = self.store.signal(space, Signal::Heartbeat, hold).await?;
        if standing
            .as_ref()
            .is_some_and(|standing| standing.at > kept.at)
        {
            return Err(Halt::Moved);
        }
        let value = spell::beat(kept.at);
        self.keep_over(
            asking,
            (Signal::Heartbeat, hold),
            (kept, value),
            standing.as_ref(),
        )
        .await
    }

    /// Keeps what happened at each address of `kept` where a wake is owed, or that a pass looked at it
    /// and called nobody, and moves when it is looked at next, over what the conversation read of it: one
    /// something happened at since, or that a step moved since, is decided again. All go in one write,
    /// so that a pass over many addresses costs one commit. The door or the card
    /// that brought it is kept before it, so that what looks at it finds that; and the courier's loop is
    /// woken where one is looked at at once.
    pub(crate) async fn keep_looked(
        &self,
        asking: &mut Asking<'_>,
        kept: &[(Id, kernel::shape::seats::wakes::Looked)],
    ) -> Result<(), Halt> {
        if kept.is_empty() {
            return Ok(());
        }
        let mut keeping = Vec::new();
        for (about, looked) in kept {
            let key = (Signal::Looked, about.clone());
            let read = match asking.stood.values.get(&key) {
                Some(read) => read.clone(),
                None => (self.store)
                    .signal(&self.setting.space, Signal::Looked, about)
                    .await?
                    .map(|kept| kept.value),
            };
            let (signal, about) = key;
            let value = store::Kept {
                at: asking.now,
                value: spell::door::looked(*looked),
                due: Some(looked.next),
            };
            keeping.push((
                store::ValueOver {
                    signal,
                    about,
                    read,
                },
                value,
            ));
        }
        let (_, decided) = self.pinned(asking).await?;
        moved((self.store.keep_each(&self.setting.space, keeping, decided)).await)?;
        if (kept.iter()).any(|(_, looked)| looked.next <= asking.now) {
            self.nudger.nudge(&self.setting.space);
        }
        Ok(())
    }

    /// Keeps a registration's door or its card, `value`, as [`Machine::keep_door`] does, and decides
    /// it again where it is not the one that stood and a step has landed since its reads. A step that
    /// found another there, or none, landed before this one was kept, or is decided again
    /// (`admit::step::rests`): what one that landed left, as a wake with no door to be called at, is
    /// found by the second decision, which finds this one standing.
    async fn keep_said(
        &self,
        asking: &mut Asking<'_>,
        about: (Signal, &Id),
        kept: kernel::shape::ledger::Kept,
        value: Vec<u8>,
    ) -> Result<(), Halt> {
        if self.keep_door(asking, about, kept, value).await? {
            // A read of no fact, which says whether the head has moved.
            self.rows(asking, By::Facts(Vec::new())).await?;
        }
        Ok(())
    }

    /// Keeps a door or a card on a registration, `value`, over the value it found kept, and says
    /// whether that was another: one kept over a value another door or card moved since is decided
    /// again.
    async fn keep_door(
        &self,
        asking: &mut Asking<'_>,
        (signal, about): (Signal, &Id),
        kept: kernel::shape::ledger::Kept,
        value: Vec<u8>,
    ) -> Result<bool, Halt> {
        let standing = self
            .store
            .signal(&self.setting.space, signal, about)
            .await?;
        let another = (standing.as_ref()).is_none_or(|standing| standing.value != value);
        self.keep_over(asking, (signal, about), (kept, value), standing.as_ref())
            .await?;
        Ok(another)
    }

    /// Keeps a cursor shown through, the registration's at the seat, at the place in the order the
    /// conversation read at, over the position it found kept, and returns the position held after
    /// it; one behind the position kept writes nothing, and one kept over a position another cursor
    /// moved is decided again.
    async fn keep_cursor(
        &self,
        asking: &mut Asking<'_>,
        (registration, seat): (&Id, &Seat),
        position: Head,
        kept: kernel::shape::ledger::Kept,
    ) -> Result<Head, Halt> {
        let about = spell::cursor(registration, seat);
        let space = &self.setting.space;
        let standing = self.store.signal(space, Signal::Cursor, &about).await?;
        let held = match &standing {
            Some(standing) => Some(spell::read_position(&standing.value).map_err(
                |spell::Unread(what)| {
                    Halt::fault(format!(
                        "a value the store holds does not read back: {what}"
                    ))
                },
            )?),
            None => None,
        };
        let furthest = turn::furthest(held, position);
        if furthest > position {
            return Ok(furthest);
        }
        let value = spell::position(position);
        self.keep_over(
            asking,
            (Signal::Cursor, &about),
            (kept, value),
            standing.as_ref(),
        )
        .await?;
        Ok(furthest)
    }

    /// Keeps what the plane kept of a signal about `about`, its bytes `value`, at the place in the
    /// order the conversation read at, over the value `standing` it found kept; one kept over a
    /// value another moved since is decided again.
    async fn keep_over(
        &self,
        asking: &mut Asking<'_>,
        (signal, about): (Signal, &Id),
        (kept, value): (kernel::shape::ledger::Kept, Vec<u8>),
        standing: Option<&store::Kept>,
    ) -> Result<(), Halt> {
        let (_, decided) = self.pinned(asking).await?;
        let value = store::Kept {
            at: kept.at,
            value,
            due: kept.due,
        };
        let read = standing.map(|standing| standing.value.as_slice());
        let kept = (self.store)
            .keep_over(&self.setting.space, (signal, about), value, decided, read)
            .await;
        moved(kept)
    }

    /// Commits what followed on the signal's way, where anything did, as one step at the head the
    /// conversation pinned, after what the plane kept of the signal; a pull's turn is written in
    /// that step, over the turn its decider was answered.
    async fn follow(
        &self,
        writing: &Writing<'_>,
        heard: &Heard,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<(), Halt> {
        if heard.due.is_empty() {
            return Ok(());
        }
        let mut step = self.framed(&heard.facts, asking, known).await?;
        step.entries = (heard.due.iter())
            .map(|entry| recorded(entry, &[]))
            .collect();
        step.heads.clone_from(&heard.heads);
        if let Ok(Some(Signalled::Pull { turn: pulled, .. })) = &heard.kept {
            step.turns = vec![over(pulled, &asking.stood)];
        }
        self.landing(writing, asking, step).await?;
        Ok(())
    }
}

/// A signal decided and not yet kept.
pub(crate) struct Decided<'a> {
    /// What the kernel heard of it.
    pub(crate) heard: Heard,
    /// What it was decided at: the time, and the head its reads pinned.
    pub(crate) asking: Asking<'a>,
    /// The answers it was decided on.
    pub(crate) known: Box<Answers>,
}

/// What one decision of a signal came to: what was heard; or none, where what it rests on had
/// moved, and it is decided again.
pub(crate) fn settled<T>(heard: Result<T, Halt>) -> Result<Option<T>, Failed> {
    match heard {
        Ok(heard) => Ok(Some(heard)),
        Err(Halt::Moved) => Ok(None),
        Err(Halt::Failed(failed)) => Err(failed),
    }
}

/// The halt of a keep over what was read: none where it was kept, decided again where what stood
/// moved, and unsure or the store's error where the call failed.
fn moved(kept: Result<Keep, store::Error>) -> Result<(), Halt> {
    match kept {
        Ok(Keep::Kept) => Ok(()),
        Ok(Keep::Moved) => Err(Halt::Moved),
        Err(error) => Err(Halt::unwritten(error)),
    }
}
