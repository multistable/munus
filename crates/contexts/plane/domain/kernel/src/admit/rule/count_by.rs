// SPDX-License-Identifier: Apache-2.0
//! A `rule` that names the attribute of identity the guards count by, by the scope's owner (§6.7,
//! §10).
//!
//! The attribute is named once, in the charter, as a declared name, and a `count_by` that names
//! none clears it (§10): it is one fact of its scope (`Fact::Attribute`), which the next replaces.
//! It is for the guards alone, never eligibility, `distinct_from` or `revoke` (§10). Its entry
//! names no fact, as the kit records.
//!
//! The text has a charter written by the scope's owner (§6.1, §10's table of entry forms), and the
//! reference model admits a `count_by` by any party: a party other than the owner is neither
//! admitted nor refused, and stops as not built.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, entry};
use crate::shape::ask::{NotBuilt, Stop, Verdict};
use crate::shape::ledger::{Bookmark, Fact, Name, Time};
use crate::shape::parties::Author;
use crate::shape::rules::{Attribute, Scope};

/// Returns the verdict of a `count_by` naming `attribute`, or none, by `author`, the scope's
/// owner where `owns`, read at `at`: admitted, it puts the attribute the scope's charter names,
/// none where it names none, and its entry names no fact.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a `count_by` by a party other than the scope's owner.
pub fn checks(
    made: &Made,
    attribute: Option<&Name>,
    (author, owns): (Author, bool),
    at: Bookmark,
    now: Time,
) -> Result<Verdict, Stop> {
    if !owns {
        return Err(Stop::NotBuilt(NotBuilt(
            "a `count_by` by a party other than the scope's owner",
        )));
    }
    let named = Attribute {
        scope: Scope::Space(made.space.clone()),
        name: attribute.cloned(),
    };
    Ok(admitted(
        entry(made, author, at, now, &[]),
        vec![Fact::Attribute(named)],
        Vec::new(),
        None,
    ))
}
