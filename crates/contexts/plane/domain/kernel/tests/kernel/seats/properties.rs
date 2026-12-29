// SPDX-License-Identifier: Apache-2.0
//! The properties of seats and holds (§11), each a plain function over a state or the acts that
//! made it, which says what broke and where. Each states its terms itself: which seats a hold
//! covers by the laws' reading of the text, the places in force when a hold began by the upper
//! end it keeps from then, a token's order by its generation and revision, and who is eligible by
//! the role's own field; none asks the kernel's functions.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::ledger::State;
use munus_kernel::shape::ledger::{Fact, Generation, Revision};
use munus_kernel::shape::parties::Principal;
use munus_kernel::shape::seats::{Eligible, Hold, Holder, Live, Role, Seat};

use crate::seats::laws::holds;
use crate::seats::walk::Decided;

/// P1, capacity, for seats: at every seat of `universe`, the units of the live holds that cover
/// it never exceed the upper end of the places in force when the latest of them began.
pub fn p1(state: &State, universe: &[Seat]) -> Result<(), String> {
    let live: Vec<&Live> = state
        .facts
        .values()
        .filter_map(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => Some(live),
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .collect();
    for seat in universe {
        let covering: Vec<&&Live> = live
            .iter()
            .filter(|live| holds(&live.region, seat))
            .collect();
        let Some(latest) = covering.iter().max_by_key(|live| live.taken) else {
            continue;
        };
        let units: u32 = covering.iter().map(|live| live.units).sum();
        if latest.limit.is_some_and(|limit| units > limit) {
            return Err(format!(
                "P1: {seat:?} is covered by {units} units, over the {:?} places in force when \
                 {:?} began",
                latest.limit, latest.id
            ));
        }
    }
    Ok(())
}

/// P10, its last sentence: no take fixes a token of one place that is not larger than every one
/// fixed before it. A take fixes the token of a hold it puts whose revision is the take's own.
pub fn p10(run: &[Decided]) -> Result<(), String> {
    let mut fixed: Vec<(Generation, Revision)> = Vec::new();
    for decided in run {
        let Ok(entry) = &decided.verdict.act else {
            continue;
        };
        for fact in &decided.verdict.facts {
            let Fact::Hold(Hold::Live(live)) = fact else {
                continue;
            };
            if live.token.revision != Some(entry.revision) {
                continue;
            }
            let token = (live.token.generation, entry.revision);
            if let Some(before) = fixed.iter().find(|before| **before >= token) {
                return Err(format!(
                    "P10: {:?} fixed the token {token:?}, not larger than {before:?} fixed before",
                    live.id
                ));
            }
            fixed.push(token);
        }
    }
    Ok(())
}

/// Returns whether `who` was eligible for a seat of `role` as it stood (§3.2): any principal, the
/// principals it names, or its declarer, nothing being offered in the walks that call this.
fn eligible(role: &Role, who: &Principal) -> bool {
    match &role.eligible {
        Eligible::Any => true,
        Eligible::Principals(named) => named.contains(who),
        Eligible::Declarer => role.declarer == *who,
    }
}

/// P14, eligibility: no hold exists whose holder was not eligible when it was taken. Each take
/// admitted that puts a registration of its taker is judged against the role as it stood before
/// it; a first register, which declares the role, makes its taker the declarer.
pub fn p14(run: &[Decided]) -> Result<(), String> {
    for decided in run {
        let (Stated::Take(Taking::Seat(take)), Ok(_)) = (&decided.stated, &decided.verdict.act)
        else {
            continue;
        };
        let taker = Holder::Principal(decided.by.clone());
        let holds = decided.verdict.facts.iter().any(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => live.holder == taker,
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Clause(_)
            | Fact::Set(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => false,
        });
        let was = decided
            .role
            .as_ref()
            .is_none_or(|role| eligible(role, &decided.by));
        if holds && !was {
            return Err(format!(
                "P14: {:?} holds {:?}, though it was not eligible when it took it",
                decided.by, take.seat
            ));
        }
    }
    Ok(())
}
