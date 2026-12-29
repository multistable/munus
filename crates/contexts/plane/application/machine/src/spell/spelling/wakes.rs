// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::seats::wakes`: what is owed of wakes at an address.

use kernel::shape::seats::wakes;

fields!(wakes::Wakes {
    id,
    to,
    requests,
    called,
    next,
    moved
});
fields!(wakes::Looked {
    brought,
    over,
    next
});
fields!(wakes::Request {
    of,
    task,
    asked,
    came,
    by
});
fields!(wakes::Called {
    id,
    of,
    task,
    calls,
    until,
    again,
    through,
    charged
});
