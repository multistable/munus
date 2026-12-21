// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::task` that an entry or a fact of a spelled kind holds.

use kernel::shape::task;

cases!(task::Task { Gated(first), Waiting(first), Taken(first), Working(first), Closed(first) });
fields!(task::Gated {
    id,
    envelope,
    message,
    to,
    history
});
fields!(task::Waiting {
    id,
    envelope,
    message,
    to,
    taken_on,
    aside,
    history
});
fields!(task::Taken {
    id,
    envelope,
    message,
    to,
    custody,
    taken_on,
    history
});
fields!(task::Working {
    id,
    envelope,
    message,
    to,
    custody,
    taken_on,
    history
});
fields!(task::Closed {
    id,
    envelope,
    message,
    to,
    ended,
    ending,
    taken_on,
    aside,
    history
});
fields!(task::History {
    stamp,
    turn,
    gated,
    formers,
    releases,
    redrives,
    offer,
    joined,
    acts,
    pause,
    set,
    hands,
    said,
    wakes,
    positions,
});
fields!(task::Noted { at, position });
cases!(task::Position {
    Gated,
    Waiting,
    Taken,
    Working,
    InputRequired,
    SetAside,
    Closed
});
fields!(task::Arrival { of, wake });
cases!(task::Wake { Granted(first), Ended, Folded, Deferred(first) });
fields!(task::Granted { at, ends, owed });
fields!(task::Owed { to, calls, next });
cases!(task::Deferral { Guard, Share, Card });
fields!(task::Handing {
    counts,
    next,
    taken
});
fields!(task::Custody {
    custodian,
    source,
    milestones
});
cases!(task::Ending { Completed(first), Refused(first), Canceled(first), Expired });
fields!(task::Stamp { depth, nearest });
fields!(task::Former {
    custody,
    ended,
    changed
});
fields!(task::Acted {
    registration,
    incarnation,
    revision,
    time
});
fields!(task::Pause {
    length,
    taken,
    reply,
    unanswered
});
cases!(task::Custodian { Runtime(first), Seat { seat, principal } });
fields!(task::Milestones {
    handed,
    taken,
    shown
});
cases!(task::By {
    Attention,
    Answer,
    Report
});
cases!(task::Reason {
    Declined,
    Failed,
    Gone
});
cases!(task::Canceled { Party, Close });
cases!(task::Changed {
    Released,
    Transferred,
    Returned,
    TakenBack,
    Ended
});
fields!(task::Reply { since, by, asked });
