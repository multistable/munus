// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions about doors, answered from the driver's space (§8.4): a registration's
//! door and card, as their signals left them; the hands at its door and the last hand ended at
//! each of its keys, as the steps that moved them left them; what waits under a region, and what is
//! gated at the caps of its seats; the tasks at a seat owed a wake; and the doors whose hands ran
//! out by a time, which the kernel says (`ledger::state::run_out`).

use kernel::ledger;
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::seats::Region;
use kernel::shape::task::Task;

use crate::kernel::Kernel;

/// Answers `question` into `into` where it asks about a door; any other it leaves.
pub fn answer(space: &Kernel, question: &Question, into: &mut Answers) {
    let state = &space.state;
    if let Question::Door(id) = question {
        into.put::<kind::Door>(id.clone(), state.doors.get(id).cloned());
    } else if let Question::Card(id) = question {
        into.put::<kind::Card>(id.clone(), state.cards.get(id).copied());
    } else if let Question::Hands(id) = question {
        into.put::<kind::Hands>(id.clone(), state.hands.get(id).cloned().unwrap_or_default());
    } else if let Question::Keyed(key) = question {
        into.put::<kind::Keyed>(key.clone(), state.keyed.get(key).cloned());
    } else if let Question::Under(region) = question {
        into.put::<kind::Under>(region.clone(), under(space, region));
    } else if let Question::Owed(region) = question {
        let owed = kernel::seats::door::owed(state.facts.values(), region);
        into.put::<kind::Owed>(region.clone(), owed);
    } else if let Question::Wakes(seat) = question {
        let kept = state.facts.get(&kernel::rules::wakes::key(seat));
        into.put::<kind::Wakes>(
            seat.clone(),
            kept.and_then(kernel::rules::wakes::of).cloned(),
        );
    } else if let Question::Waking(region) = question {
        let waking = (state.facts.values().filter_map(kernel::rules::wakes::of))
            .filter(|wakes| kernel::seats::region::covers(region, &wakes.to));
        into.put::<kind::Waking>(region.clone(), waking.cloned().collect());
    } else if let Question::Looked(address) = question {
        into.put::<kind::Looked>(address.clone(), state.looked.get(address).copied());
    } else if let Question::Capped(region) = question {
        let capped = kernel::rules::room::capped(state.facts.values(), region);
        into.put::<kind::Capped>(region.clone(), capped);
    } else if let Question::RunOut(at) = question {
        into.put::<kind::RunOut>(*at, ledger::state::run_out(state, *at));
    } else if let Question::Doors(()) = question {
        let doors = (state.hands.iter()).map(|(id, hands)| (id.clone(), hands.clone()));
        into.put::<kind::Doors>((), doors.collect());
    }
}

/// Each task of `space` waiting under `region`, not set aside, at a seat the region covers, in the
/// order of their ids, as a store's read by overlap of regions finds it.
fn under(space: &Kernel, region: &Region) -> Vec<Task> {
    kernel::seats::door::under(space.state.facts.values(), region)
}
