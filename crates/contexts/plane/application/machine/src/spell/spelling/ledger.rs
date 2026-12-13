// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::ledger` that an entry or a fact of a spelled kind holds.

use kernel::shape::ledger;

fields!(ledger::Entry {
    generation,
    revision,
    time,
    author,
    act,
    declared,
    id,
    digest,
    outcome,
    effects,
});
one!(ledger::Generation);
one!(ledger::Revision);
fields!(ledger::Bookmark {
    generation,
    revision
});
one!(ledger::Time);
one!(ledger::Id);
one!(ledger::Digest);
cases!(ledger::Outcome { Admitted, Gated, Applied { due } });
fields!(ledger::Effect { fact });
one!(ledger::Name);
fields!(ledger::Budget {
    meter,
    amount,
    drawn_on
});
one!(ledger::Space);
one!(ledger::Meter);
one!(ledger::Amount);
