// SPDX-License-Identifier: Apache-2.0
//! Step 4 at doors (§8.2, step 4; §8.4, rule 4): a task whose deadline closes it stands, in what
//! the pass moves at doors, as the pass left it, and the door that serves its seat is touched where
//! it waited there. A door touched later in the same pass re-keys what waits under its region as
//! the store still holds it, and would read the expired task as waiting at its seat: so it would
//! undo the expiry and hand the task again. And a key whose first task expired while the key waited
//! for its next attempt would hold every task behind with no due time: touched, the door makes the
//! next first there due at the key's time (`waiting`). A hand outstanding for the task stays so, as
//! an ending leaves it, until the door replies or the hand runs out.

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::doors::queue::serving;
use crate::react::doors::Rung;
use crate::saying::task;
use crate::shape::ask::{Round, Stop};
use crate::shape::task::Task;

/// Returns `rung` with each of `owed` that `fallen` closed by its deadline as the pass left it, so
/// that no later step at a door reads it as waiting at its seat; and, for each that waited at its
/// seat, its key touched at each door that serves it, so that its entry leaves the door's queue
/// where the queue held it, and the next first there is keyed again (`waiting`), the holders of
/// every such seat asked together.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of a seat or a door is not known.
pub fn ended(
    mut rung: Rung,
    owed: &[&Task],
    fallen: &Fallen,
    round: &mut Round<'_>,
) -> Result<Rung, Stop> {
    let mut seats = Vec::new();
    for found in owed {
        let Some(after) = super::tasks::stepped(fallen, task::id(found))
            .filter(|after| task::position(after) == task::Position::Closed)
        else {
            continue;
        };
        rung.moved(after.clone());
        if task::position(found) == task::Position::Waiting && !seats.contains(task::to(found)) {
            seats.push(task::to(found).clone());
        }
    }
    for (door, keys) in serving(&seats, round)? {
        for key in keys {
            rung.touch_key(&door, &key);
        }
    }
    Ok(rung)
}
