// SPDX-License-Identifier: Apache-2.0
//! The machine as one value: the store it writes through, the anchor it keeps its counts in, the
//! space it serves, with its owner and the lines that stand in it (§5; §6.7), the seam it nudges
//! its space's follower through, and that follower. What it answers an act and a read, and how it
//! fails. How it makes a space, its first generation and its lines at their defaults, is in
//! `machine/space.rs`.

use std::fmt;
use std::sync::Arc;

use kernel::rules::guards::{self, Guard};
use kernel::shape::ask::{Held, Missing, Reacted, Stop, Verdict};
use kernel::shape::ledger::{Bookmark, Name, Space, Window};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Clause, Effect, Layer, Line, Modal, Reads, RolloutState, Scope};
use wire::{ActName, Content, Digest, Reason};

mod block;
pub(crate) mod follower;
mod space;
mod told;

pub use block::BLOCK;
pub(crate) use block::{Unreserved, Writing};
pub(crate) use space::bound;
pub(crate) use told::PutBackTold;
#[cfg(test)]
mod tests;

pub(crate) use follower::Follower;

/// The machine: it admits an act through a store ([`Machine::admit`]) and reads as a reader
/// ([`Machine::read`]), and decides nothing of its own. It holds no clock: its time is the
/// store's (`store::Ledger::time`; §1.1). It nudges its space for each step it lands, through the
/// host's seam where one was given ([`Machine::nudging`]), and holds the waits on its space in its
/// follower ([`Machine::wait`]).
///
/// A start makes its space ([`Machine::make`]), then records a restore owed its reaction
/// ([`Machine::restored`]), before it serves. A machine made without the second records none: it
/// refuses every act and read past a restore that no start recorded, as not built, and never
/// serves one.
#[derive(Debug)]
pub struct Machine<S, A> {
    /// The store it reads and commits through.
    pub(crate) store: S,
    /// The anchor it keeps its counts of made ids and its highest revision issued in, each a
    /// block ahead of what it uses (`machine/block.rs`).
    pub(crate) anchor: A,
    /// What it holds of its anchor: the marks it last read or advanced it to, and the ids it made
    /// below them.
    pub(crate) reserved: std::sync::Mutex<block::Reserved>,
    /// One write of the space at a time: each try of a write holds it from before its first read
    /// until its commit is answered, first come first served, so that in this process no write
    /// moves the head under another; a caller dropped while it waits leaves its place.
    pub(crate) writers: tokio::sync::Mutex<()>,
    /// The space it serves.
    pub(crate) setting: Setting,
    /// What it nudges its space's follower through.
    pub(crate) nudger: Nudger,
    /// Its space's follower, which holds the waits on it.
    pub(crate) follower: Follower,
    /// What rings its doors, where it was given one: a door's URL is held to what it admits.
    pub(crate) door: Ringer,
    /// The head at which its courier's pass met the cap of a conversation's rounds, where it did:
    /// the pass is not made again until the head moves.
    pub(crate) stalled: std::sync::Mutex<Option<Bookmark>>,
    /// The roles its host's settings declare, its charter, each of whose `rule` it refuses
    /// `chartered`, but its host's own ([`Machine::chartering`]).
    pub(crate) charter: Vec<Name>,
    /// The lines of §6.7 its host's settings set, each of whose `rule` it refuses
    /// `limit_chartered`, but its host's own ([`Machine::limiting`]).
    pub(crate) limits: Vec<Name>,
    /// What it tells each act it refuses, where it was given one ([`Machine::refusing`]).
    pub(crate) refusals: Refusals,
    /// What it tells where it finds its store or anchor put back, where it was given one
    /// ([`Machine::telling_put_back`]).
    pub(crate) put_back: PutBackTold,
}

/// How the id of a `rule` that a host's charter makes begins: the wire reads no act whose id
/// begins so, so the host's settings alone make one.
pub(crate) use wire::CHARTER;

impl<S, A> Machine<S, A> {
    /// Returns the machine that serves the space `setting` names through `store`, keeping its
    /// counts in `anchor`, nudging nothing.
    #[must_use]
    pub const fn new(store: S, anchor: A, setting: Setting) -> Self {
        Self {
            store,
            anchor,
            reserved: std::sync::Mutex::new(block::Reserved::new()),
            writers: tokio::sync::Mutex::const_new(()),
            setting,
            nudger: Nudger(None),
            follower: Follower::new(),
            stalled: std::sync::Mutex::new(None),
            door: Ringer(None),
            charter: Vec::new(),
            limits: Vec::new(),
            refusals: Refusals(None),
            put_back: PutBackTold(None),
        }
    }

    /// Returns the same machine, which refuses `chartered` each `rule` of one of `roles`, the
    /// roles its host's settings declare, that the plane would admit: after the act's id is looked
    /// up, so that a retry is answered as it was recorded, and after the kernel's judgement, so
    /// that its refusals come first, and before the commit, so that nothing is written or
    /// counted. A `rule` under an id that begins `charter:`, which the host's own charter makes,
    /// is not refused.
    #[must_use]
    pub fn chartering(mut self, roles: Vec<Name>) -> Self {
        self.charter = roles;
        self
    }

    /// Returns the same machine, which refuses `limit_chartered` each `rule` that sets one of
    /// `lines`, the lines of §6.7 its host's settings set, that the plane would admit, where and as
    /// [`Machine::chartering`] refuses a role's: a `rule` under an id that begins `charter:` is
    /// not refused.
    #[must_use]
    pub fn limiting(mut self, lines: Vec<Name>) -> Self {
        self.limits = lines;
        self
    }

    /// Returns the same machine, which holds the URL a door is opened at to what `door`, what
    /// rings its doors, admits: a door no bell can reach is refused as it opens.
    #[must_use]
    pub fn ringing(mut self, door: std::sync::Arc<dyn door::Door>) -> Self {
        self.door = Ringer(Some(door));
        self
    }

    /// Returns the same machine, which tells `tell` each act it refuses, once, as it answers it
    /// ([`Machine::act`]): where the plane refused it, or the host's charter
    /// or lines did; never an act it does not read, a refusal whose reason is not the registry's,
    /// a signal or a read.
    #[must_use]
    pub fn refusing(mut self, tell: impl Fn(Refused) + Send + Sync + 'static) -> Self {
        self.refusals = Refusals(Some(Arc::new(tell)));
        self
    }

    /// Returns the same machine, which tells `tell` each time a call finds the store or the anchor
    /// put back under it ([`Failed::PutBack`]), as that call fails: from any call, act, read,
    /// signal or reaction, as many times as one finds it, so `tell` returns at once, waits on
    /// nothing and never panics, and being told twice is, to it, being told once.
    #[must_use]
    pub fn telling_put_back(mut self, tell: impl Fn() + Send + Sync + 'static) -> Self {
        self.put_back = PutBackTold(Some(Arc::new(tell)));
        self
    }

    /// Returns whether it serves `space`.
    #[must_use]
    pub fn serves(&self, space: &Space) -> bool {
        self.setting.space == *space
    }

    /// Returns the store it writes through.
    #[must_use]
    pub const fn store(&self) -> &S {
        &self.store
    }
}

/// The space a machine serves, as a value given at its making: its name, its owner, and each
/// line of §6.7 that stands in it. A line that does not stand is not named: the guard does not
/// hold at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    /// The space.
    pub space: Space,
    /// The principal that holds its `owner` seat.
    pub owner: Principal,
    /// Each line that stands, by its guard's name.
    pub standing: Vec<Standing>,
}

/// One line of §6.7 that stands in a space: its guard's name and the line, at its bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The guard's name, which the kernel's clause and its measure share.
    pub guard: Name,
    /// The line, at its bound.
    pub line: Line,
}

impl Setting {
    // jscpd:ignore-start: a line of §6.7 as a clause of the grammar, as the replayer's driver
    // makes one from the kit's lines
    /// The clauses of the lines that stand, one for each, as the kernel's `Rules` question takes
    /// them: each reads its line, with the grammar's effect for its guard.
    pub(crate) fn clauses(&self) -> Vec<Clause> {
        self.standing
            .iter()
            .map(|standing| Clause {
                name: standing.guard.clone(),
                scope: Scope::Space(self.space.clone()),
                layer: Layer::Grammar,
                modal: Modal::MustNot,
                rollout: RolloutState::Enforce,
                reads: Reads::Line(standing.line.clone()),
                effect: Guard::named(&standing.guard.0)
                    .and_then(guards::effect)
                    .unwrap_or(Effect::Refuse),
            })
            .collect()
    }
    // jscpd:ignore-end
}

/// Returns the window the repeats guard counts over among `clauses`: the rolling window of its line
/// in force, a length, the owner's where one is set, else the setting's (§6.2: "less than that
/// length before"; `guards::line`); none where it has no line. A guard that counts over a window of
/// its own adds it with its piece.
///
/// # Errors
///
/// As `guards::line`, for the clauses of the repeats guard.
pub(crate) fn window(clauses: &[Clause]) -> Result<Option<Window>, Stop> {
    Ok(guards::line(clauses, Guard::Repeats)?
        .and_then(|line| match line.bound {
            Bound::Length(window) => Some(window),
            Bound::PerWindow {
                count: _,
                window: _,
            }
            | Bound::Count(_)
            | Bound::Share(_) => None,
        })
        .map(Window::Rolling))
}

/// What the machine answers an act it took to its end: its admission, landed, retried, refused
/// by its host's settings, or refused. Named apart from the kernel's outcome `admitted`, which a refused act does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admission {
    /// The act landed: its step is durable, and this is the space's head after it.
    Landed {
        /// The space's head after the step.
        at: Bookmark,
        /// The kernel's verdict, which the step wrote.
        verdict: Box<Verdict>,
    },
    /// The act was a retry under its id of an act recorded with the same digest (§8.1, step 2):
    /// nothing was written or counted, and this is that act as recorded and what it answered.
    Retried {
        /// The kernel's verdict: the act's own entry as recorded and its receipt, appending
        /// nothing.
        verdict: Box<Verdict>,
    },
    /// The act was a `rule` of a role its host's settings declare, which the plane would have
    /// admitted ([`Machine::chartering`]): nothing was written or counted.
    Chartered {
        /// The role.
        role: Name,
    },
    /// The act was a `rule` that sets a line of §6.7 its host's settings set, which the plane
    /// would have admitted ([`Machine::limiting`]): nothing was written or counted.
    LimitChartered {
        /// The first line it sets that the settings set, in the act's order.
        line: Name,
    },
    /// The kernel refused the act. It was counted; what fell due on its way, where anything did,
    /// was committed alone.
    Refused {
        /// The kernel's verdict.
        verdict: Box<Verdict>,
        /// The space's head after what fell due was committed, or none where nothing did.
        at: Option<Bookmark>,
        /// The count of refusals of its code, rule and author, after it: its author as the kernel
        /// names it (`Made::author`).
        counted: u64,
    },
}

/// What the machine answers a courier's pass it took to its end (§8.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Nothing had fallen due: nothing was written.
    Quiet,
    /// What had fallen due was held, each fact at a reaction the kernel has not built: nothing was
    /// written, and each stays due for the next pass.
    Held(Vec<Held>),
    /// What had fallen due landed: its step is durable, and this is the space's head after it.
    /// What it held, where it held anything, is among what the kernel recorded.
    Landed {
        /// The space's head after the step.
        at: Bookmark,
        /// What the kernel's `React` recorded, which the step wrote.
        reacted: Box<Reacted>,
    },
}

impl Pass {
    /// Returns each fact the pass held at a reaction the kernel has not built, in the order it met
    /// them: left out of what it wrote, each stays due as it stood.
    #[must_use]
    pub fn held(&self) -> &[Held] {
        match self {
            Self::Quiet => &[],
            Self::Held(held) => held,
            Self::Landed { reacted, .. } => &reacted.held,
        }
    }

    /// Returns the bells the pass leaves its caller to ring: each hand it recorded at a door,
    /// outstanding there, in the order recorded. A hand is recorded, then called (§8.4, rule 1):
    /// only a pass whose step landed has any, so that no door is called for a hand the ledger does
    /// not hold, and a hand another writer recorded first is that writer's to ring.
    #[must_use]
    pub fn bells(&self) -> Vec<kernel::shape::hand::Outstanding> {
        let Self::Landed { reacted, .. } = self else {
            return Vec::new();
        };
        let recorded =
            |id: &kernel::shape::ledger::Id| reacted.due.iter().any(|entry| entry.id == *id);
        let mut bells: Vec<_> = (reacted.doors.iter())
            .flat_map(|(_, hands)| hands.outstanding.iter())
            .filter(|hand| recorded(&hand.id))
            .cloned()
            .collect();
        bells.sort_by_key(|hand| hand.at);
        bells
    }

    /// Returns the wakes' calls the pass leaves its caller to make: each it recorded, in the order
    /// recorded. A call is recorded, then made (§8.4, rule 7): only a pass whose step landed has
    /// any, so that no door is called for a call the ledger does not hold.
    #[must_use]
    pub fn calls(&self) -> &[kernel::shape::hand::Call] {
        match self {
            Self::Quiet | Self::Held(_) => &[],
            Self::Landed { reacted, .. } => &reacted.calls,
        }
    }
}

/// Why the machine took an act or a read to no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The kernel stopped at a check it has not built, or asked what the machine has not built,
    /// in the words of either, and nothing was written; or the wire holds no words for the kernel's
    /// answer to an act ([`Machine::act`]), a refusal whose code its registry does not hold, which
    /// the plane counted after it committed what fell due on its author's own facts (§8.1, step 4).
    /// A signal brings nothing up to date (§1.3), so where it is one ([`Machine::heard`]), refused
    /// or not, nothing was written either.
    NotBuilt(String),
    /// The kernel or the machine stopped at a check that refuses, whose refusal the plane has not
    /// built: in the words of a check not built, with the case it met. Nothing was written, as at
    /// a check not built.
    Refuses(Refuses),
    /// The store or its anchor was put back under the running machine, which serves it no more:
    /// the era a call first reads at is not the anchor's, or its head is behind the anchor's
    /// generation, in words that name both. It is no refusal of the specification, and nothing
    /// was written.
    PutBack(String),
    /// The kernel's answers did not fit together, or a held value did not read back. Nothing was
    /// written.
    Fault(String),
    /// The store or the anchor refused a call. The act's own entry was not written; where the
    /// refusal's count failed, what fell due on its way may have been committed before it.
    Store(store::Error),
    /// The store did not answer the commit: the act may or may not have landed.
    Unsure(store::Error),
}

/// A check that refuses, whose refusal the plane has not built: the case it met, and its words,
/// which are those of a check not built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refuses {
    /// What the check met.
    pub case: Case,
    /// The check, in its own words.
    pub words: String,
}

/// What a check that refuses met, as [`Refuses`] says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// No task, where the act names one (§8.1).
    Task,
    /// No set, where the act names one (§8.1).
    Set,
    /// No message, where the act names one (§8.1).
    Message,
    /// A fact that a message is about which is no task, set or message: one that exists, of a kind
    /// no message is about (§4.3).
    Thread,
    /// A value that the wire takes for a field, in a form the field does not take: a seat not
    /// written `<role>/<key>`, or a guard's line in another form than its own.
    Form,
    /// An act made as `owner` where only a seat may make it: a take of a seat (§3.3).
    Owner,
}

impl From<Missing> for Case {
    /// Returns the case of what the kernel's lookup met, `missing`.
    fn from(missing: Missing) -> Self {
        match missing {
            Missing::Task => Self::Task,
            Missing::Set => Self::Set,
            Missing::Message => Self::Message,
            Missing::Thread => Self::Thread,
        }
    }
}

/// The nudge of a host's seam, as a machine holds it.
pub(crate) type Nudging = Arc<dyn Fn(&Space) + Send + Sync>;

/// What rings a machine's doors, where it was given one.
#[derive(Clone, Default)]
pub(crate) struct Ringer(pub(crate) Option<std::sync::Arc<dyn door::Door>>);

impl std::fmt::Debug for Ringer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self.0 {
            Some(_) => "Ringer(…)",
            None => "Ringer(none)",
        })
    }
}

/// An act the plane refused, as a host's log may say it: what its caller was answered, but its
/// words. Its code and who can clear it are its reason's. It names no role: a refused act's seat
/// may name one nobody declared, a word its caller chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The word of the act.
    pub act: ActName,
    /// The digest of its id, as of a content that is the id's text: its caller chose the id.
    pub id: Digest<Content>,
    /// The reason it was refused for.
    pub reason: Reason,
}

/// What a machine tells each act it refuses, where its host gave it one.
#[derive(Clone, Default)]
pub(crate) struct Refusals(pub(crate) Option<Arc<dyn Fn(Refused) + Send + Sync>>);

impl Refusals {
    /// Tells `refused`, where there is one to tell.
    pub(crate) fn tell(&self, refused: Refused) {
        if let Some(tell) = &self.0 {
            tell(refused);
        }
    }
}

impl fmt::Debug for Refusals {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Refusals")
            .field(&self.0.as_ref().map(|_| "a seam"))
            .finish()
    }
}

/// What a machine nudges its space's follower through, for each step it lands: the nudge of the
/// host's seam it was given, or none.
#[derive(Clone, Default)]
pub(crate) struct Nudger(pub(crate) Option<Nudging>);

impl Nudger {
    /// Nudges the follower of `space`, where a seam was given.
    pub(crate) fn nudge(&self, space: &Space) {
        if let Some(nudge) = &self.0 {
            nudge(space);
        }
    }
}

impl fmt::Debug for Nudger {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Nudger")
            .field(&self.0.as_ref().map(|_| "a seam"))
            .finish()
    }
}
