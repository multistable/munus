// SPDX-License-Identifier: Apache-2.0
//! Each pass over the tasks that wait at the seat: each taken while fewer than the front's bound
//! are held at the agent, and carried.

use std::sync::Arc;
use std::time::Duration;

use super::held::Held;
use super::take::{Took, took};
use super::{Fronted, launch};

/// How long a pass that took nothing waits before the next: the seat's wait is answered at once
/// while a task waits there, one the front may not take among them.
const BETWEEN: Duration = Duration::from_secs(1);

/// Takes each of `tasks`, which wait at the seat, while fewer than the front's bound are `held`, and
/// carries each it took. One it carries already waits at munus again, released there or its hold
/// ended: it is taken again under the carry it has, which goes on with the same task at the agent,
/// or is followed by another where it stopped as lost meanwhile ([`Held::retook`]). A pass that took
/// nothing waits a moment, so that no task it may not take makes it spin.
pub(super) async fn pass(front: &Arc<Fronted>, held: &Held, tasks: Vec<String>) {
    let mut taken = false;
    for task in tasks {
        let carried = held.has(&task);
        // A stop takes nothing more: what it holds is given back as it stands.
        if front.stopping() {
            return;
        }
        if !carried && held.full(front.start.at_once) {
            continue;
        }
        // The task counts against the bound while its take is unknown, so that nothing is taken
        // past it. One carried is counted already, and added again only where its take is unknown.
        if !carried {
            held.add(&task);
        }
        match took(front, &task).await {
            Took::Taken => {
                taken = true;
                // One whose carry left as it was taken has nobody on it: it is carried anew.
                if !(carried && held.retook(&task)) {
                    launch(front, held, task);
                }
            }
            Took::NotOurs if carried => {}
            Took::NotOurs => held.remove(&task),
            // Left among those held: the stop that follows gives it back.
            Took::Unknown => held.add(&task),
        }
    }
    if !taken {
        let _stopped = front.paused(BETWEEN).await;
    }
}
