// SPDX-License-Identifier: Apache-2.0
//! A space as the machine makes it, so that a host decides neither: its first generation, which
//! the anchor holds from before its first step (§1.1), and the lines of §6.7 that a send meets,
//! each standing at its default.

use kernel::rules::guards::Guard;
use kernel::shape::ledger::{Generation, Id, Name, Revision, Space, Time};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Line, Share};
use store::{Advance, Anchor, By, Ledger};

use crate::machine::{Failed, Machine, Setting, Standing};

/// The generation a space is made at (§1.1).
const FIRST: Generation = Generation(1);

/// A day, in seconds.
const DAY: u64 = 86_400;

/// The fold of a space's wakes by default, 15 minutes, in seconds (§6.7, the row `wakes`).
const FOLD: u64 = 900;

impl Setting {
    /// Returns the setting of the space `space`, owned by `owner`, in which each line of §6.7 that
    /// a send meets stands at its default ([`Standing::defaults`]).
    #[must_use]
    pub fn new(space: Space, owner: Principal) -> Self {
        Self {
            space,
            owner,
            standing: Standing::defaults(),
        }
    }
}

impl Standing {
    /// Returns each line of §6.7 that a send meets, at the default its table gives, in
    /// admission's order (`guards::SEND`): hops 4; repeats a window of a day; the rate 30 an hour
    /// and the burst 10 a minute; the limit for a pair 20 in a day; the caps 20 unattended and 100
    /// gated; and a principal's share of each, one half. Then the lines on wakes a send that owes
    /// one meets (§8.4, rule 7), as the table's row `wakes` gives them (`docs/spec/kernel.md`,
    /// line 517: "12 a day; a fold of 15 minutes", and "Each principal has a share of one half"):
    /// 12 wakes at an address in a day, a fold of 900 seconds, and a principal's share of one half
    /// of the 12.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        let per = |count, window| Bound::PerWindow {
            count,
            window: Time(window),
        };
        [
            (Guard::Hops, Some(Bound::Count(4))),
            (Guard::Repeats, Some(Bound::Length(Time(DAY)))),
            (Guard::Rate, Some(per(30, 3_600))),
            (Guard::Burst, Some(per(10, 60))),
            (Guard::Pair, Some(per(20, DAY))),
            (Guard::Unattended, Some(Bound::Count(20))),
            (Guard::Gated, Some(Bound::Count(100))),
            (Guard::Share, Share::new(1, 2).map(Bound::Share)),
            (Guard::Wakes, Some(Bound::Count(12))),
            (Guard::Fold, Some(Bound::Length(Time(FOLD)))),
            (Guard::WakesShare, Share::new(1, 2).map(Bound::Share)),
        ]
        .into_iter()
        .filter_map(|(guard, bound)| {
            bound.map(|bound| Self {
                guard: Name(guard.name().to_owned()),
                line: Line { bound },
            })
        })
        .collect()
    }
}

impl<S: Ledger, A: Anchor> Machine<S, A> {
    /// Makes the space it serves where it is new: where the anchor holds no generation of it and
    /// its ledger holds no entry, the anchor moves to its first generation. Where the anchor holds
    /// one, nothing changes, as at a restart.
    ///
    /// # Errors
    ///
    /// The store's error where the anchor or the ledger cannot be read, or the anchor refuses the
    /// move, as it refuses one that another writer made first; and not built where the anchor holds
    /// no generation of a space whose ledger holds entries, since no generation is the machine's to
    /// guess. Neither moves the anchor.
    pub async fn make(&self) -> Result<(), Failed> {
        let space = &self.setting.space;
        let anchored = self.anchor.read().await.map_err(Failed::Store)?;
        if anchored.generations.contains_key(space) {
            return Ok(());
        }
        let read =
            (self.store.read(space, By::Fact(Id(String::new()))).await).map_err(Failed::Store)?;
        if read.head.revision != Revision(0) {
            return Err(Failed::NotBuilt(format!(
                "the anchor holds no generation of the space `{}`, whose ledger holds entries",
                space.0.0
            )));
        }
        let first = Advance {
            generations: vec![(space.clone(), FIRST)],
            ..Advance::default()
        };
        self.anchor.advance(first).await.map_err(Failed::Store)?;
        Ok(())
    }

    /// Reads its anchor, and the head of the space it serves from its store, so that its caller
    /// knows that both answer: what a server's readiness asks. It moves nothing.
    ///
    /// # Errors
    ///
    /// The store's error where the anchor or the store cannot be read.
    pub async fn ready(&self) -> Result<(), Failed> {
        self.anchor.read().await.map_err(Failed::Store)?;
        let head = By::Fact(Id(String::new()));
        (self.store.read(&self.setting.space, head).await).map_err(Failed::Store)?;
        Ok(())
    }
}
