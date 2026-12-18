// SPDX-License-Identifier: Apache-2.0
//! The state of a task as A2A names it, by its position in munus or how it ended, and what its
//! status says beside it: a row for each, and a test over every one that fails where one is added.

use a2a::TaskState;
use wire::{Detail, Ending, Open, Position, TaskSeen};

/// What the message of a task's status is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Says {
    /// None.
    Nothing,
    /// The last message that joined the task and that its sender did not say, where there is one:
    /// the question it waits on, or the holder's last word.
    TheHolderSLast,
    /// That its deadline passed.
    Expired,
}

impl Says {
    /// Returns what it is in words, as the page's table of states writes it; nothing for none.
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::Nothing => "",
            Self::TheHolderSLast => "the last message its sender did not say, where there is one",
            Self::Expired => "that its deadline passed",
        }
    }
}

/// The state of an open task at each position, and what its status says.
///
/// Taking a task lays no duty on its holder (§4.4), so one taken is submitted and not yet working;
/// and one the plane set aside waits again to be taken.
pub(crate) const OPEN: [(Position, TaskState, Says); 6] = [
    (Position::Gated, TaskState::Submitted, Says::Nothing),
    (Position::Waiting, TaskState::Submitted, Says::Nothing),
    (Position::Taken, TaskState::Submitted, Says::Nothing),
    (Position::SetAside, TaskState::Submitted, Says::Nothing),
    (Position::Working, TaskState::Working, Says::Nothing),
    (
        Position::InputRequired,
        TaskState::InputRequired,
        Says::TheHolderSLast,
    ),
];

/// The state of a task that ended, by how it did and its detail, and what its status says. A task
/// ends in no other way: what else [`Detail`] names ends a set.
pub(crate) const ENDED: [(Ending, Option<Detail>, TaskState, Says); 9] = [
    (
        Ending::Completed,
        Some(Detail::Answer),
        TaskState::Completed,
        Says::Nothing,
    ),
    (
        Ending::Completed,
        Some(Detail::Report),
        TaskState::Completed,
        Says::Nothing,
    ),
    (
        Ending::Completed,
        Some(Detail::Attention),
        TaskState::Completed,
        Says::Nothing,
    ),
    (
        Ending::Refused,
        Some(Detail::Declined),
        TaskState::Rejected,
        Says::TheHolderSLast,
    ),
    (
        Ending::Refused,
        Some(Detail::Failed),
        TaskState::Failed,
        Says::TheHolderSLast,
    ),
    (
        Ending::Refused,
        Some(Detail::Gone),
        TaskState::Failed,
        Says::TheHolderSLast,
    ),
    (Ending::Canceled, None, TaskState::Canceled, Says::Nothing),
    (
        Ending::Canceled,
        Some(Detail::AtTheClose),
        TaskState::Canceled,
        Says::Nothing,
    ),
    (Ending::Expired, None, TaskState::Failed, Says::Expired),
];

/// Returns the state `task` is in, and what its status says; none where it stands as this version
/// of munus names no word for.
pub(super) fn standing(task: &TaskSeen) -> Option<(TaskState, Says)> {
    let Open::Known(position) = &task.position else {
        return None;
    };
    if *position != Position::Closed {
        return (OPEN.iter())
            .find(|(at, _, _)| at == position)
            .map(|(_, state, says)| (state.clone(), *says));
    }
    let Some(Open::Known(ending)) = &task.ending else {
        return None;
    };
    let detail = match &task.detail {
        Some(Open::Known(detail)) => Some(detail),
        Some(Open::Unknown(_)) => return None,
        None => None,
    };
    (ENDED.iter())
        .find(|(by, of, _, _)| by == ending && of.as_ref() == detail)
        .map(|(_, _, state, says)| (state.clone(), *says))
}

#[cfg(test)]
mod tests {
    use wire::{Detail, Ending, Position};

    use super::{ENDED, OPEN};

    /// Every position of an open task and every ending has a row, so that one added to either fails
    /// here until it is given A2A's state.
    ///
    /// Scenario: every position but `closed`, and every ending, of those the wire holds.
    ///
    /// Expected behavior:
    /// - each position is in the table of open tasks once, and nothing else is;
    /// - each ending is in the table of ended tasks.
    #[test]
    fn every_position_and_every_ending_has_a_row() {
        let open: Vec<&Position> = OPEN.iter().map(|(position, _, _)| position).collect();
        let without: Vec<&Position> = (Position::ALL.iter())
            .filter(|position| open.iter().filter(|one| *one == position).count() != 1)
            .collect();
        let unended: Vec<&Ending> = (Ending::ALL.iter())
            .filter(|ending| !ENDED.iter().any(|(by, _, _, _)| by == *ending))
            .collect();

        assert_eq!(without, [&Position::Closed]);
        assert_eq!(open.len(), Position::ALL.len() - 1);
        assert_eq!(unended, Vec::<&Ending>::new());
        let refused: Vec<_> = (ENDED.iter())
            .filter(|(by, _, _, _)| *by == Ending::Refused)
            .map(|(_, detail, _, _)| *detail)
            .collect();
        assert_eq!(
            refused,
            [Detail::Declined, Detail::Failed, Detail::Gone].map(Some)
        );
    }
}
