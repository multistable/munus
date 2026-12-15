// SPDX-License-Identifier: Apache-2.0
//! A task as the wire carries what is seen of it: where it stands, and how it ended.

use kernel::saying::task::Position as Stands;
use kernel::shape::task::{By, Canceled, Ending as Ended, Reason, Task};
use wire::{Detail, Ending, Open, Position, TaskSeen};

/// Returns what is seen of `task` at `position`, and how it ended where it has, not unattended.
pub(super) fn task_seen(task: &Task, position: Stands) -> TaskSeen {
    let mut seen = TaskSeen::new(match position {
        Stands::Gated => Position::Gated,
        Stands::Waiting => Position::Waiting,
        Stands::Taken => Position::Taken,
        Stands::Working => Position::Working,
        Stands::InputRequired => Position::InputRequired,
        Stands::SetAside => Position::SetAside,
        Stands::Closed => Position::Closed,
    });
    if let Task::Closed(closed) = task {
        let (ending, detail) = ended(closed.ending);
        seen.ending = Some(Open::Known(ending));
        seen.detail = detail.map(Open::Known);
    }
    seen
}

/// Returns how a task ended, and its detail where it has one, in the wire's words (§4.5).
const fn ended(ending: Ended) -> (Ending, Option<Detail>) {
    match ending {
        Ended::Completed(By::Answer) => (Ending::Completed, Some(Detail::Answer)),
        Ended::Completed(By::Report) => (Ending::Completed, Some(Detail::Report)),
        Ended::Completed(By::Attention) => (Ending::Completed, Some(Detail::Attention)),
        Ended::Refused(Reason::Declined) => (Ending::Refused, Some(Detail::Declined)),
        Ended::Refused(Reason::Failed) => (Ending::Refused, Some(Detail::Failed)),
        Ended::Refused(Reason::Gone) => (Ending::Refused, Some(Detail::Gone)),
        Ended::Canceled(Canceled::Party) => (Ending::Canceled, None),
        Ended::Canceled(Canceled::Close) => (Ending::Canceled, Some(Detail::AtTheClose)),
        Ended::Expired => (Ending::Expired, None),
    }
}
