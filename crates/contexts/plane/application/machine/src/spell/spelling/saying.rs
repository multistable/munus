// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::saying` that an entry or a fact of a spelled kind holds.

use kernel::shape::saying;

fields!(saying::Message {
    id,
    envelope,
    to,
    thread,
    synopsis,
    content
});
fields!(saying::Synopsis {
    question,
    summary,
    guidance,
    entities
});
cases!(saying::ClosingRule { One, KOfN(first), Majority, All, None });
cases!(saying::Rest { Cancel, Detach });
cases!(saying::SetDefault {
    Stop,
    Proceed,
    Escalate
});
