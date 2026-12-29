// SPDX-License-Identifier: Apache-2.0
//! A line and its set (§4.7): how copies under a line close together. A line over a single copy is
//! refused, and so is one whose number is above the copies or below one. With a line the plane
//! holds one more task, the set, and each copy is owed to it: a copy's ending is served to the
//! set's tally and never to its sender, and counts only before the close. What a line counts is
//! the distinct principals that held to its end a copy completed by an answer, a report or
//! attention, at one seat, and each address apart across the seats of a selection. The set closes
//! once: `completed` where its line is met; `refused`, the reason
//! `failed`, where every copy has ended and it was not, which never happens under `none`; `expired`
//! at its deadline; `canceled` by its sender. Its close ends the copies still open where its `rest`
//! is `cancel` or its sender canceled it, a detached copy ends by itself or at the set's deadline,
//! and its sender is told one ending, the set's.

use alloc::vec::Vec;

use crate::saying::copies::taker;
use crate::saying::send::{Addressed, Closing};
use crate::saying::task;
use crate::shape::ask::Fault;
use crate::shape::ledger::{Fact, Id, Time};
use crate::shape::parties::Principal;
use crate::shape::saying::{Closed, ClosingRule, Counted, Ending, Of, Open, Rest, Set, Tally};
use crate::shape::seats::Seat;
use crate::shape::task::{Changed, Ending as Ended, Task};

/// Returns the code a send's line is refused with over `copies` copies at its address, where it is
/// refused (§4.7; §8.1, the act's shape): a line over a single copy first, then its number, above
/// the copies (`line_past_copies`) or below one (`line_below_one`).
#[must_use]
pub const fn refused(line: ClosingRule, copies: u32) -> Option<&'static str> {
    if copies == 1 {
        return Some("line_over_one_copy");
    }
    match line {
        ClosingRule::KOfN(k) if k > copies => Some("line_past_copies"),
        ClosingRule::KOfN(0) => Some("line_below_one"),
        ClosingRule::KOfN(_)
        | ClosingRule::One
        | ClosingRule::Majority
        | ClosingRule::All
        | ClosingRule::None => None,
    }
}

/// Returns how many principals must count for `line` to be met over `copies` copies: one for
/// `one`, k for `k_of_n(k)`, more than half of them for `majority` and all of them for `all`; none
/// for `none`, which closes on no number, so that its set runs to its deadline (§4.7).
#[must_use]
pub fn needed(line: ClosingRule, copies: usize) -> Option<usize> {
    match line {
        ClosingRule::One => Some(1),
        ClosingRule::KOfN(k) => Some(usize::try_from(k).unwrap_or(usize::MAX)),
        ClosingRule::Majority => Some(copies / 2 + 1),
        ClosingRule::All => Some(copies),
        ClosingRule::None => None,
    }
}

/// Who and what a set opened by a send is: its id, its root, the seat and principal of its sender,
/// its copies in their order, and whom the send was to, which fixes what its line counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    /// The set's id.
    pub id: Id,
    /// The message whose copies it holds.
    pub root: Id,
    /// The seat the send was made as.
    pub sender: Seat,
    /// The principal that made it.
    pub principal: Principal,
    /// The copies the send opened, in order.
    pub copies: Vec<Id>,
    /// Whom the send was to: one seat, or a selection.
    pub to: Addressed,
}

/// Returns the set that a send under `closing` opens, `opening`, open, with the deadline of every
/// copy and nothing yet served or counted (§4.7): its line counts distinct principals where its
/// copies are at one seat, and each address apart where they are at the seats of a selection.
#[must_use]
pub fn opened(opening: Opening, closing: Closing, deadline: Time) -> Set {
    let Opening {
        id,
        root,
        sender,
        principal,
        copies,
        to,
    } = opening;
    let counted = match to {
        Addressed::Seat(_) => Counted::Principals(Vec::new()),
        Addressed::Selection(_) => Counted::Addresses(Vec::new()),
    };
    Set::Open(Open {
        id,
        root,
        sender,
        principal,
        line: closing.line,
        rest: closing.rest,
        default: closing.default,
        deadline,
        of: Of::Copies(copies),
        tally: Tally {
            served: Vec::new(),
            counted,
            late: Vec::new(),
        },
    })
}

/// Returns `set` with the ending of `copy` served to its tally (§4.6, §4.7): kept in the order
/// served; and, while the set is open, where the copy was completed, by an answer, a report or
/// attention, the principal that held it to its end counted once at one seat, and with its address
/// across the addresses of a selection, each apart.
#[must_use]
pub fn told(mut set: Set, copy: &Task) -> Set {
    let counts = open(&set);
    let tally = tally_mut(&mut set);
    tally.served.push(task::id(copy).clone());
    if counts && let Some(principal) = completed_by(copy) {
        match &mut tally.counted {
            Counted::Principals(principals) => {
                if !principals.contains(principal) {
                    principals.push(principal.clone());
                }
            }
            Counted::Addresses(addresses) => {
                let counted = (task::to(copy).clone(), principal.clone());
                if !addresses.contains(&counted) {
                    addresses.push(counted);
                }
            }
            // An ask opens no copy: what it counts is its answers, which `saying::ask` keeps.
            Counted::Answers(_) => {}
        }
    }
    set
}

/// Returns how many count towards a set's line: its distinct principals, its addresses, each with
/// its principal, or the principals that answered an ask (§4.7).
#[must_use]
pub const fn count(counted: &Counted) -> usize {
    match counted {
        Counted::Principals(principals) => principals.len(),
        Counted::Addresses(addresses) => addresses.len(),
        Counted::Answers(answers) => answers.len(),
    }
}

/// Returns the principal that held `copy` to its end, where it ended completed: an answer, a
/// report and attention each complete a task (§4.5, §4.7).
fn completed_by(copy: &Task) -> Option<&Principal> {
    match copy {
        Task::Closed(closed) => match closed.ending {
            Ended::Completed(_) => closed
                .history
                .formers
                .iter()
                .rev()
                .find(|former| former.changed == Changed::Ended)
                .map(|former| taker(&former.custody.custodian)),
            Ended::Refused(_) | Ended::Canceled(_) | Ended::Expired => None,
        },
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
    }
}

/// Returns how an open set closes now, its copies as `copies` holds them: `completed` where its
/// line is met, over its copies or an ask's expected set; for copies, `refused`, with its default,
/// where every copy has ended and it was not, which never happens under `none`; none while neither
/// holds, and for a set that has closed. An ask is never refused: it runs to its deadline (§4.7).
#[must_use]
pub fn closes(set: &Set, copies: &[Task]) -> Option<Ending> {
    let open = match set {
        Set::Open(open) => open,
        Set::Closed(_) => return None,
    };
    let size = match &open.of {
        Of::Copies(ids) => ids.len(),
        Of::Ask(asked) => asked.expected.len(),
    };
    let needed = needed(open.line, size);
    if needed.is_some_and(|needed| count(&open.tally.counted) >= needed) {
        return Some(Ending::Completed);
    }
    match &open.of {
        Of::Copies(_) => {
            let ended = copies.iter().all(|copy| !task::open(copy));
            (ended && needed.is_some()).then_some(Ending::Refused(open.default))
        }
        Of::Ask(_) => None,
    }
}

/// Returns `set` closed at `now` with `ending`, what it counted standing as it is (§4.7).
///
/// # Errors
///
/// A [`Fault`] for a set that has closed: a set closes once (P6).
pub fn closed(set: Set, ending: Ending, now: Time) -> Result<Set, Fault> {
    match set {
        Set::Open(Open {
            id,
            root,
            sender,
            principal,
            line,
            rest,
            default,
            deadline,
            of,
            tally,
        }) => Ok(Set::Closed(Closed {
            id,
            root,
            sender,
            principal,
            line,
            rest,
            default,
            deadline,
            of,
            tally,
            ended: now,
            ending,
        })),
        Set::Closed(_) => Err(Fault("a close of a set that has closed")),
    }
}

/// Returns whether a close with `ending` ends each copy still open, `canceled` at the close: where
/// the set's `rest` is `cancel`, and, whatever its `rest`, where its sender canceled it (§4.7).
#[must_use]
pub const fn cancels(ending: Ending, rest: Rest) -> bool {
    match (ending, rest) {
        (Ending::Canceled, _) | (_, Rest::Cancel) => true,
        (Ending::Completed | Ending::Refused(_) | Ending::Expired(_), Rest::Detach) => false,
    }
}

/// Returns `set` with the answer of `principal` to a copy that had ended, or to an ask that had
/// closed, kept as late, which counts for nothing, whether the set is open or closed, as the
/// reference model keeps it (§4.5, §4.7).
#[must_use]
pub fn late(mut set: Set, principal: &Principal) -> Set {
    tally_mut(&mut set).late.push(principal.clone());
    set
}

/// Returns the deadline of an open set where it has come by `now`, the instant itself included
/// (§4.7, §5); none for a set that has closed, or whose deadline is still to come.
#[must_use]
pub const fn due(set: &Set, now: Time) -> Option<Time> {
    match set {
        Set::Open(open) if open.deadline.0 <= now.0 => Some(open.deadline),
        Set::Open(_) | Set::Closed(_) => None,
    }
}

/// Returns the set a fact is, where it is one.
#[must_use]
pub const fn of(fact: &Fact) -> Option<&Set> {
    match fact {
        Fact::Set(found) => Some(found),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// Returns the word of a set's ending, as the entry that closes it states it (§4.7).
#[must_use]
pub const fn word(ending: Ending) -> &'static str {
    match ending {
        Ending::Completed => "completed",
        Ending::Refused(_) => "refused",
        Ending::Expired(_) => "expired",
        Ending::Canceled => "canceled",
    }
}

/// Returns whether a set is open.
#[must_use]
pub const fn open(set: &Set) -> bool {
    match set {
        Set::Open(_) => true,
        Set::Closed(_) => false,
    }
}

/// Returns a set's id.
#[must_use]
pub const fn id(set: &Set) -> &Id {
    match set {
        Set::Open(open) => &open.id,
        Set::Closed(closed) => &closed.id,
    }
}

/// Returns a set's root: the message whose copies it holds.
#[must_use]
pub const fn root(set: &Set) -> &Id {
    match set {
        Set::Open(open) => &open.root,
        Set::Closed(closed) => &closed.root,
    }
}

/// Returns the seat a set's send was made as, and the principal that made it: the party it is
/// owed to.
#[must_use]
pub const fn sender(set: &Set) -> (&Seat, &Principal) {
    match set {
        Set::Open(open) => (&open.sender, &open.principal),
        Set::Closed(closed) => (&closed.sender, &closed.principal),
    }
}

/// Returns a set's copies, in the order its send opened them; none for an ask.
#[must_use]
pub fn copies(set: &Set) -> &[Id] {
    match held_for(set) {
        Of::Copies(ids) => ids,
        Of::Ask(_) => &[],
    }
}

/// Returns what a set is held for: copies, or an ask.
#[must_use]
pub const fn held_for(set: &Set) -> &Of {
    match set {
        Set::Open(open) => &open.of,
        Set::Closed(closed) => &closed.of,
    }
}

/// Returns a set's deadline, every copy's.
#[must_use]
pub const fn deadline(set: &Set) -> Time {
    match set {
        Set::Open(open) => open.deadline,
        Set::Closed(closed) => closed.deadline,
    }
}

/// Returns how a set closes: its line, what its close does to its copies still open, and its
/// default.
#[must_use]
pub const fn closing(set: &Set) -> Closing {
    let (line, rest, default) = match set {
        Set::Open(open) => (open.line, open.rest, open.default),
        Set::Closed(closed) => (closed.line, closed.rest, closed.default),
    };
    Closing {
        line,
        rest,
        default,
    }
}

/// Returns a set's tally.
#[must_use]
pub const fn tally(set: &Set) -> &Tally {
    match set {
        Set::Open(open) => &open.tally,
        Set::Closed(closed) => &closed.tally,
    }
}

/// Returns a set's tally, to change in place: what is served to it, and late answers, which leave
/// its position as it is.
const fn tally_mut(set: &mut Set) -> &mut Tally {
    match set {
        Set::Open(open) => &mut open.tally,
        Set::Closed(closed) => &mut closed.tally,
    }
}
