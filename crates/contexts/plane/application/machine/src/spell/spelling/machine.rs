// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::machine` that an entry or a fact of a spelled kind holds.

use kernel::shape::machine;

cases!(machine::Reaction {
    Hand,
    Wake,
    Pass,
    End,
    Close,
    TakeBack,
    SetAside,
    ApplyDefault,
    RecordBreach,
    ChangeStatus,
    Reveal,
    Overrun,
    Gate,
    Unanswered,
    Restore,
});
fields!(machine::Audience {
    parties,
    grade,
    timing
});
cases!(machine::Grade {
    Existence,
    Envelope,
    Content
});
cases!(machine::Timing { Now, Frozen(first) });
fields!(machine::Refusal { code, rule, values });
cases!(machine::Values {
    None,
    Nearest(first),
    Missed { address, nearest },
    Address(first),
    Most(first),
    Unattended { address, count },
    Recorded(first),
    Left(first),
    Holders(first),
    Past { line, until },
    State(first),
});
