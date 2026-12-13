// SPDX-License-Identifier: Apache-2.0
//! Step 4 at doors (§8.2, step 4; §8.4, rules 4 and 5): a task whose deadline closes it stands, in
//! what the pass moves at doors, as the pass left it. A door touched later in the same pass, by a
//! hand's run-out or a hand made, re-keys what waits under its region as the store still holds it,
//! and would read the expired task as waiting at its seat: so it would undo the expiry and hand the
//! task again. A hand outstanding for the task stays so, as an ending leaves it, until the door
//! replies or the hand runs out.

use crate::admit::due::Fallen;
use crate::react::doors::Rung;
use crate::saying::task;
use crate::shape::task::Task;

/// Returns `rung` with each of `owed` that `fallen` closed by its deadline as the pass left it, so
/// that no later step at a door reads it as waiting at its seat.
#[must_use]
pub fn ended(mut rung: Rung, owed: &[&Task], fallen: &Fallen) -> Rung {
    for found in owed {
        if let Some(after) = super::tasks::stepped(fallen, task::id(found))
            .filter(|after| task::position(after) == task::Position::Closed)
        {
            rung.moved(after.clone());
        }
    }
    rung
}
