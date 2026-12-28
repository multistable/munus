// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::turn` that a turn holds.

use kernel::shape::turn;

cases!(turn::Turn { Open(first), Ended(first) });
fields!(turn::Open {
    name,
    registration,
    incarnation,
    opened,
    fetched
});
fields!(turn::Ended {
    name,
    registration,
    incarnation,
    opened,
    fetched,
    ended,
    by
});
fields!(turn::Fetched {
    task,
    revision,
    time
});
cases!(turn::By {
    Attend(first),
    Hour,
    Registration
});
one!(turn::Head);
