// SPDX-License-Identifier: Apache-2.0
//! A signal as the wire carries it (`wire::Signal`), a pull or a cursor made as an agent's seat,
//! heard as the kernel's (`Pull`, `Show`) and answered in the wire's words: what munus kept of it
//! (`wire::Signalled`), or the plane's refusal with the guard that refused. A registration's door
//! and card are heard as the kernel's `Opening` by `Open` and `Carding` by `Describe`, and answered
//! with the door as it stands, and how many tasks waiting under its registration it made due to be
//! handed, or the card as it stands, with its registration. A door rings a bell: one whose hands
//! carry a task's content is not built, and the wire names none. What a card says its address is for
//! the kernel never hears: it is kept beside the card, in the words it came in
//! (`spell::door::carded`).
//!
//! A pull is made as the seat its `as` names, at the seat its `at` names, or at that same seat
//! where it names none (§4.6). It shows every task its turn has fetched, by this pull or one
//! before it, that is open and in the custody the kernel lets a pull fetch it in (`pull::held`), in
//! the order of the seat's head. So the answer to a turn's last pull shows whatever its `attend`
//! may then end, and a pull whose answer was lost, or any later one, shows the same tasks again,
//! the turn's one showing of each counted once, the kernel fetching nothing twice. The plane cannot
//! know that an answer never came: what a runtime whose pull went unanswered owes before it attends
//! is said where a pull is published (`wire::Pull::tasks`), and `tests/machine/journey/spoken/walk.rs`
//! keeps to it. A cursor has no part in it: it is one position on the head, which outlives the turn and the session that reported
//! it, and passes earlier tasks that nobody was shown.
//!
//! A task the pull names that has met the line of showings is never fetched: the kernel sets it
//! aside in the pull's own step, which serves its `aside` to its sender and the scope's owner, and
//! nothing to the puller. So the answer leaves it out and shows the pull's other tasks, and a later
//! pull that names it is refused `not_held`, since the plane has it back (§4.5).
//!
//! Each task comes with its message as the puller reads it, as a read of the message gives it
//! (`speak/message.rs`): what its envelope holds, and what it says where the puller reads it at the
//! grade of content and the act carried any content. Every message is read before anything is kept,
//! as the seat the pull is made as: one the machine cannot read, or whose content is no JSON text,
//! stops the pull, which keeps nothing. A pull is decided again once its messages are read, so that
//! what moved meanwhile is not shown as it stood.
//!
//! A cursor names no seat in the kernel: the registration that reports it is its principal's at
//! the seat its task is at (§4.6). It answers the position munus holds after it, the furthest
//! reported, so one behind it is answered that; or none, where the plane keeps nothing of it, a
//! task unknown, not held, not yet on its seat's head, or a principal that does not attend its
//! seat, whatever seat it is made as. One the kernel would keep at a seat other than the one it is
//! made as stops as not built and keeps nothing.
//!
//! A refusal finds its reason where an act's does ([`reason`]), and stops as not built, naming the
//! code and the guard that refused, where one did, where the wire's registry holds none. Unlike an
//! act, a pull or a cursor brings nothing up to date (§1.3), and a refused one is not counted: so
//! where it is refused, or stops, for any of these, nothing was written.

use std::collections::BTreeMap;

use kernel::admit::cursor::Sight;
use kernel::admit::pull::{self, Fetch};
use kernel::doors::open::{Describe, Open};
use kernel::project::Reader;
use kernel::saying::task;
use kernel::saying::turn::{self, Pull, Show};
use kernel::seats::door::{Carding, Opening};
use kernel::shape::ask::{self, Question, kind};
use kernel::shape::hand::Carries;
use kernel::shape::ledger::{Id, Name, Signalled as Kept, Space, Time};
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::seats::{Card, Seat, Waking};
use store::{Anchor, Beside, Ledger};
use wire::{
    AgentSeat, CardKept, CursorKept, DoorKept, MessageSeen, Natural, PullKept, Refusal, Shown,
    Signal, Signalled, Text,
};

use super::message::{Viewed, message_seen, spelled, text};
use super::{cards, forms, reason};
use crate::converse::{AGAIN, Halt, overtaken};
use crate::machine::{Failed, Machine, Writing};
use crate::signal::{Decided, settled};

/// What the machine answers a signal the wire carried, in the wire's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// What munus kept of it: a pull's turn and the tasks it shows, or the position a cursor
    /// leaves.
    Kept(Signalled),
    /// The plane refused it (§8.1): the refusal, its reason the kernel's code, and the guard that
    /// refused, by its name in §6.7, where one did.
    Refused {
        /// The refusal.
        refusal: Refusal,
        /// The guard that refused, where one did.
        rule: Option<Text>,
    },
}

/// What each task a pull may show has for a message, by the task's id, as the puller reads it; a
/// message never changes, so one read is good for every decision of the pull.
type Messages = BTreeMap<Id, MessageSeen>;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Hears the signal `signal` as the wire carries it, made by the principal named `principal`,
    /// in the space the machine serves: a pull or a cursor, read as the kernel's, heard
    /// ([`Machine::signal`]), and answered in the wire's words.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a signal this version does not know, and what the module says
    /// stops; a fault, for a refusal whose code the wire's registry does not hold; a refusal
    /// worded `malformed`, for a seat not written `<role>/<key>`; and whatever
    /// [`Machine::signal`] fails with.
    pub async fn heard(&self, principal: &Text, signal: &Signal) -> Result<Heard, Failed> {
        let acting = Principal(Name(principal.as_str().to_owned()));
        if let (Signal::Door(door), Some(ringing)) = (signal, &self.door.0)
            && let Err(why) = ringing.admits(door.url.as_str())
        {
            return Ok(Heard::Refused {
                refusal: Refusal::door_unreachable(&door.url, &text(&why)?),
                rule: None,
            });
        }
        let hearing = hearing(&self.setting.space, principal, signal)?;
        let mut messages = Messages::new();
        for _ in 0..AGAIN {
            let writing = self.writing().await;
            let (writing, acting) = (&writing, &acting);
            let heard = match &hearing {
                Hearing::Pull(pull) => self.pulled(writing, acting, pull, &mut messages).await,
                Hearing::Cursor(show, seat) => {
                    self.shown_through(writing, acting, show, seat).await
                }
                Hearing::Door(opening) => self.door_opened(writing, acting, opening).await,
                Hearing::Card(carding, says) => {
                    (self.card_said(writing, acting, carding, says.as_deref())).await
                }
            };
            if let Some(heard) = settled(heard)? {
                return Ok(heard);
            }
        }
        Err(overtaken())
    }

    /// Hears a pull once: decided, the message of each task it shows read into `messages` where it
    /// was not yet, then kept. Where one was read, the pull is decided again before it is kept,
    /// since what it rests on may have moved while the store was read.
    async fn pulled(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        pull: &Pull,
        messages: &mut Messages,
    ) -> Result<Heard, Halt> {
        let mut decided = self.decided::<Fetch>(acting, pull).await?;
        let tasks = self.shows(&mut decided, acting, pull).await?;
        let unread: Vec<Id> = (tasks.iter())
            .map(|(task, _)| task)
            .filter(|task| !messages.contains_key(task))
            .cloned()
            .collect();
        if !unread.is_empty() {
            let reader = Reader {
                credential: pull.credential.clone(),
                seat: pull.seat.clone(),
                capacity: None,
            };
            for shown in self.read_shown(acting, &reader, &unread).await? {
                let seen = message_seen(&shown.message, shown.told.as_ref(), Viewed::Turn)?;
                let seen = seen.ok_or_else(|| {
                    Failed::NotBuilt(format!(
                        "a pull that shows the message `{}`, read at the grade of existence",
                        shown.message.id.0
                    ))
                })?;
                messages.insert(shown.task, seen);
            }
            return Err(Halt::Moved);
        }
        let shown = (tasks.iter())
            .filter_map(|(task, joined)| messages.get(task).map(|message| (task, joined, message)))
            .map(|(task, joined, message)| {
                let mut shown = Shown::new(text(&task.0)?, message.clone());
                shown.joined_messages = (joined.iter())
                    .map(|id| text(&id.0))
                    .collect::<Result<_, _>>()?;
                Ok(shown)
            })
            .collect::<Result<_, Failed>>()?;
        let turn = text(&pull.turn.0)?;
        let heard = self.keep_decided(writing, decided).await?;
        if !matches!(heard.kept, Ok(Some(Kept::Pull { .. }))) {
            return Ok(answered("pull", &heard)?);
        }
        Ok(Heard::Kept(Signalled::Pull(PullKept::new(turn, shown))))
    }

    /// The tasks a pull decided shows, in the order of the head of the seat it pulls at
    /// ([`turn::in_head_order`]): those its turn holds, whichever of its pulls fetched them, that
    /// its registration holds there as a pull may fetch them ([`pull::held`]), read at the
    /// decision's head, each with the messages that joined it by then; none where it keeps no turn.
    async fn shows(
        &self,
        decided: &mut Decided<'_>,
        acting: &Principal,
        pull: &Pull,
    ) -> Result<Vec<(Id, Vec<Id>)>, Halt> {
        let Decided {
            heard,
            asking,
            known,
        } = decided;
        let chain = (acting.clone(), pull.seat.clone(), None);
        let (Ok(Some(Kept::Pull { turn: kept, .. })), Some(Some(chain))) =
            (&heard.kept, known.get::<kind::Chain>(&chain).cloned())
        else {
            return Ok(Vec::new());
        };
        for fetched in turn::fetched(kept) {
            if known.get::<kind::Task>(&fetched.task).is_none() {
                self.answer(asking, &Question::Task(fetched.task.clone()), known)
                    .await?;
            }
        }
        let standing: Vec<(Id, bool, u32)> = (turn::fetched(kept).iter())
            .filter(|fetched| {
                (known
                    .get::<kind::Task>(&fetched.task)
                    .and_then(Option::as_ref))
                .is_some_and(|task| pull::held(task, &pull.at, acting, &chain.registration))
            })
            .map(|fetched| (fetched.task.clone(), true, 0))
            .collect();
        let head = (known.get::<kind::Head>(&pull.at)).map_or(&[][..], Vec::as_slice);
        Ok((turn::in_head_order(&standing, head).into_iter())
            .map(|(task, _, _)| {
                let found = known.get::<kind::Task>(task).and_then(Option::as_ref);
                let joined =
                    found.map_or_else(Vec::new, |found| task::history(found).joined.clone());
                (task.clone(), joined)
            })
            .collect())
    }

    /// Hears a cursor once, made as `seat`: decided, held to be one its seat reports, then kept.
    async fn shown_through(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        show: &Show,
        seat: &Seat,
    ) -> Result<Heard, Halt> {
        let decided = self.decided::<Sight>(acting, show).await?;
        if let Ok(Some(Kept::Cursor { seat: at, .. })) = &decided.heard.kept
            && at != seat
        {
            return Err(Halt::Failed(Failed::NotBuilt(format!(
                "a cursor made as `{}` of a task at `{}`: a cursor is kept at the seat its task is \
                 at, and made as that seat",
                spelled(seat),
                spelled(at)
            ))));
        }
        let heard = self.keep_decided(writing, decided).await?;
        let position = match &heard.kept {
            Ok(Some(Kept::Cursor { position, .. })) => Some(Natural::from(position.0)),
            Ok(None) => None,
            Ok(Some(_)) | Err(_) => return Ok(answered("cursor", &heard)?),
        };
        Ok(Heard::Kept(Signalled::Cursor(CursorKept::new(position))))
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Hears a door once: decided, kept, and answered as it stands.
    pub(super) async fn door_opened(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        opening: &Opening,
    ) -> Result<Heard, Halt> {
        let decided = self.decided::<Open>(acting, opening).await?;
        let heard = self.keep_decided(writing, decided).await?;
        match &heard.kept {
            Ok(Some(Kept::Door { door, wakes, .. })) => {
                let woken = u64::try_from(wakes.len()).unwrap_or(u64::MAX);
                Ok(Heard::Kept(Signalled::Door(DoorKept::new(
                    text(&door.registration.0)?,
                    text(&door.address.0)?,
                    Natural::from(door.wait.0),
                    Natural::from(u64::from(door.at_once)),
                    Natural::from(woken),
                ))))
            }
            Ok(_) | Err(_) => Ok(answered("door", &heard)?),
        }
    }

    /// Hears a card once: decided, kept beside `says`, what it says its address is for, and
    /// answered as it stands, with its registration.
    pub(super) async fn card_said(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        carding: &Carding,
        says: Option<&str>,
    ) -> Result<Heard, Halt> {
        let decided = self.decided::<Describe>(acting, carding).await?;
        let heard = self.keep_card(writing, decided, says).await?;
        match &heard.kept {
            Ok(Some(Kept::Card {
                registration, card, ..
            })) => {
                let stands = cards::seen(*card, says)?.card(text(&registration.0)?);
                Ok(Heard::Kept(Signalled::Card(CardKept::from(stands))))
            }
            Ok(_) | Err(_) => Ok(answered("card", &heard)?),
        }
    }
}

/// A signal the wire carried, as the kernel's.
enum Hearing {
    /// A pull.
    Pull(Pull),
    /// A cursor, and the seat it is made as, which the kernel's does not name.
    Cursor(Show, Seat),
    /// A door.
    Door(Opening),
    /// A card, and what it says its address is for, in the words it came in, where it says any.
    Card(Carding, Option<String>),
}

/// Returns the kernel's signal that `signal`, as the wire carries it, made by the principal named
/// `principal` in `space`, is.
///
/// # Errors
///
/// Not built, for a signal this version does not know; a refusal worded `malformed`, for a seat not written
/// `<role>/<key>`.
fn hearing(space: &Space, principal: &Text, signal: &Signal) -> Result<Hearing, Failed> {
    let credential = Credential(principal.as_str().to_owned());
    if let Signal::Pull(pull) = signal {
        let seat = made_as(space, &pull.made_as)?;
        return Ok(Hearing::Pull(Pull {
            credential,
            at: match &pull.at {
                Some(at) => forms::seat(space, "`at`", at)?,
                None => seat.clone(),
            },
            seat,
            turn: Name(pull.turn.as_str().to_owned()),
            fetch: (pull.tasks.iter())
                .map(|task| Id(task.as_str().to_owned()))
                .collect(),
        }));
    }
    if let Signal::Cursor(cursor) = signal {
        let show = Show {
            credential,
            task: Id(cursor.task.as_str().to_owned()),
        };
        return Ok(Hearing::Cursor(show, made_as(space, &cursor.made_as)?));
    }
    if let Signal::Door(door) = signal {
        return Ok(Hearing::Door(opening(credential, door)?));
    }
    if let Signal::Card(card) = signal {
        return Ok(Hearing::Card(carding(credential, card)?, says(card)?));
    }
    Err(Failed::NotBuilt(format!(
        "the machine hears a pull, a cursor, a door or a card from the wire, and no other \
         signal: {signal:?}"
    )))
}

/// Returns the kernel's opening of the door `door` carries, sent with `credential`: a door that
/// rings a bell.
///
/// # Errors
///
/// Not built, for hands at once past what 32 bits hold.
fn opening(credential: Credential, door: &wire::Door) -> Result<Opening, Failed> {
    let at_once = (door.at_once.as_ref())
        .map(|at_once| u32::try_from(at_once.get()))
        .transpose()
        .map_err(|_| Failed::NotBuilt("a door's hands at once past 4294967295".to_owned()))?;
    Ok(Opening {
        credential,
        registration: Id(door.registration.as_str().to_owned()),
        address: Name(door.url.as_str().to_owned()),
        carries: Carries::Bell,
        wait: door.wait.as_ref().map(|wait| Time(wait.get())),
        at_once,
    })
}

/// Returns the kernel's card that `card` carries, sent with `credential`: what runs at its door
/// woken by each arrival, where the card says it may be woken and that arrivals wake it; woken
/// where a send asks, where it says only that it may be woken; and never woken where it says
/// neither (§8.4, rule 7).
///
/// # Errors
///
/// Not built, for a card that says arrivals wake its runtime and that it may not be woken, which
/// the kernel's card cannot say.
fn carding(credential: Credential, card: &wire::Card) -> Result<Carding, Failed> {
    let waking = match (card.waking.wakeable, card.waking.arrivals_wake) {
        (true, true) => Waking::OnArrival,
        (true, false) => Waking::WhenAsked,
        (false, false) => Waking::Not,
        (false, true) => {
            return Err(Failed::NotBuilt(
                "a card that says arrivals wake its runtime and that it may not be woken, which \
                 the kernel's card cannot say (§8.4, rule 7)"
                    .to_owned(),
            ));
        }
    };
    Ok(Carding {
        credential,
        registration: Id(card.registration.as_str().to_owned()),
        card: Card {
            repeat_safe: card.repeat_safe,
            shared_state: card.shared_state,
            wait: card.wait.as_ref().map(|wait| Time(wait.get())),
            waking,
        },
    })
}

/// Returns what `card` says its address is for, as the wire writes it; none where it says nothing.
fn says(card: &wire::Card) -> Result<Option<String>, Failed> {
    (!card.purpose.is_unsaid())
        .then(|| serde_json::to_string(&card.purpose))
        .transpose()
        .map_err(|error| Failed::Fault(format!("what a card says was not written: {error}")))
}

/// Returns the seat a signal is made as, written `<role>/<key>`.
fn made_as(space: &Space, seat: &AgentSeat) -> Result<Seat, Failed> {
    forms::seat(space, "`as`", &seat.seat)
}

/// Returns the wire's answer to a signal named `what` the kernel heard as `heard`, which kept no
/// turn or position: its refusal, or a fault.
fn answered(what: &str, heard: &ask::Heard) -> Result<Heard, Failed> {
    match &heard.kept {
        Err(refusal) => {
            let (refusal, rule) = reason("signal", refusal)?;
            Ok(Heard::Refused { refusal, rule })
        }
        Ok(kept) => Err(Failed::Fault(format!("a {what} kept {kept:?}"))),
    }
}
