// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::act` that an entry or a fact of a spelled kind holds.

use kernel::shape::act;

cases!(act::Act {
    Take,
    Hand,
    Send,
    Ask,
    Promise,
    Assign,
    Amend,
    Release,
    Refuse,
    Answer,
    Report,
    Attend,
    Cancel,
    Revoke,
    Post,
    Witness,
    Apply,
    Watch,
    Rule,
    Grant,
    Open,
    Redact,
    Reaction(first),
});
cases!(act::Waits { Approval(first), Judged(first), Set(first), Apply });
cases!(act::Gated { Waiting(first), Passed(first), Ended(first) });
fields!(act::Waiting {
    id,
    act,
    author,
    digest,
    waits,
    expires,
    admitted,
    opens
});
fields!(act::Passed {
    id,
    act,
    author,
    digest,
    waits,
    expires,
    admitted,
    opens,
    passed
});
fields!(act::Ended {
    id,
    act,
    author,
    digest,
    waits,
    expires,
    admitted,
    opens,
    ended,
    ending
});
cases!(act::Opens { Send(first), Plan(first) });
fields!(act::Send {
    to,
    content,
    deadline,
    parent,
    stamp,
    turn,
    budgets,
    wake
});
fields!(act::Plan {
    form,
    digest,
    selection,
    deadline,
    parent,
    stamp,
    turn
});
fields!(act::Form {
    seat,
    to,
    content,
    epoch,
    deadline,
    copies,
    about,
    set,
    context
});
fields!(act::Closing {
    line,
    rest,
    default
});
cases!(act::Turned { Turn(first), None });
cases!(act::Ending { CapacityGone, Refused(first), Expired, Revoke, Stop });
fields!(act::PlanIndex {
    seat,
    digest,
    gated
});
