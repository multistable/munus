// SPDX-License-Identifier: Apache-2.0
//! A space as the machine makes it, so that a host decides neither: its first generation, which
//! the anchor holds from before its first step (§1.1), and the lines of §6.7 that a send meets,
//! each standing at its default.

use kernel::shape::ledger::{Generation, Name, Revision, Space, Time};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Line, Share};
use store::{Advance, Anchor, By, Ledger};

use crate::machine::{Failed, Machine, Setting, Standing};

/// The generation a space is made at (§1.1).
const FIRST: Generation = Generation(1);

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
    /// Returns each line of §6.7 that a send meets, at the default its table gives, as the wire
    /// writes them (`wire::LINE_DEFAULTS`), in admission's order (`guards::SEND`), then the lines
    /// on wakes a send that owes one meets (§8.4, rule 7): hops 4; repeats a window of a day; the
    /// rate 30 an hour and the burst 10 a minute; the limit for a pair 20 in a day; the caps 20
    /// unattended and 100 gated; and a principal's share of each, one half; 10,000 seats in a
    /// selection; 12 wakes at an address in a day, a fold of 15 minutes, and a principal's share of
    /// one half of the 12.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        (wire::LINE_DEFAULTS.iter())
            .filter_map(|(line, default)| {
                let bound = wire::LineValue::read((*default)?).and_then(bound)?;
                Some(Self {
                    guard: Name((*line).to_owned()),
                    line: Line { bound },
                })
            })
            .collect()
    }
}

impl<S: Ledger, A: Anchor> Machine<S, A> {
    /// Makes the space it serves where it is new: where the anchor holds no generation of it and
    /// its ledger holds no entry, the anchor moves to its first generation. Where the anchor holds
    /// one, nothing changes, as at a restart. It holds the space's place to write throughout, as a
    /// write does, so that a write of this machine waits for it. It records no restore:
    /// `Machine::restored` does, after it; a machine made without that refuses every act past a
    /// restore no start recorded, and never serves one.
    ///
    /// # Errors
    ///
    /// The store's error where the anchor or the ledger cannot be read, or the anchor refuses the
    /// move, as it refuses one that another writer made first; and not built where the anchor holds
    /// no generation of a space whose ledger holds entries, since no generation is the machine's to
    /// guess. Neither moves the anchor.
    pub async fn make(&self) -> Result<(), Failed> {
        let writing = self.writing().await;
        let space = &self.setting.space;
        let anchored = self.anchor.read().await.map_err(Failed::Store)?;
        if anchored.generations.contains_key(space) {
            return Ok(());
        }
        let read = (self.store.read(space, By::Facts(Vec::new())).await).map_err(Failed::Store)?;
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
        self.forget(&writing);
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
        let head = By::Facts(Vec::new());
        (self.store.read(&self.setting.space, head).await).map_err(Failed::Store)?;
        Ok(())
    }
}

/// Returns the kernel's bound of a line's value as the wire reads it.
pub(crate) fn bound(value: wire::LineValue) -> Option<Bound> {
    Some(match value {
        wire::LineValue::Count(count) => Bound::Count(count),
        wire::LineValue::PerWindow { count, window } => Bound::PerWindow {
            count,
            window: Time(window),
        },
        wire::LineValue::Length(seconds) => Bound::Length(Time(seconds)),
        wire::LineValue::Share { parts, of } => Bound::Share(Share::new(parts, of)?),
        // A form this build does not know has no bound of the kernel's, and none is guessed: a
        // limit that states one is refused, and a default in one does not stand.
        _ => return None,
    })
}
