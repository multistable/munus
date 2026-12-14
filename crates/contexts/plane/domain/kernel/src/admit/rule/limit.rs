// SPDX-License-Identifier: Apache-2.0
//! A `rule` that sets lines of §6.7 to other values, by the scope's owner (§6.1, §6.7, §8.1).
//!
//! Each line it sets is one clause of the scope's charter, a fact of its own found by its scope
//! and its name (`Fact::Clause`): it reads the line at its bound and has the grammar's effect for
//! its guard, since an owner "sets another value" and not another effect (§6.7). It replaces the
//! line in force for that guard, the grammar's or an earlier owner's, and may widen a default
//! (`guards::line`). It starts no epoch (§9, clause 11 starts one at `apply` alone), and a guard's
//! value reaches an open turn at once (§6.1). Its entry names no fact, as the kit records.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::acts::rule::Limited;
use crate::admit::entry::{admitted, entry, missed, refused};
use crate::admit::nearest::nearest;
use crate::rules::guards::{self, Guard};
use crate::shape::ask::{Fault, NotBuilt, Stop, Verdict};
use crate::shape::ledger::{Bookmark, Fact, Name, Time};
use crate::shape::parties::Author;
use crate::shape::rules::{Clause, Layer, Modal, Reads, RolloutState, Scope};

/// Returns the verdict of a limit by `author`, the scope's owner where `owns`, read at `at`, in
/// §8.1's order once its author is known: a party other than the owner has `no_power`; then each
/// name, in the order named, is a line of §6.7, else it is refused `undeclared` with the nearest
/// names of §6.7's lines; then each line is one admission reads, at its guard's shape. Admitted,
/// it puts one clause of the charter for each line, and its entry names no fact.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a line by the clock, which no admission reads and whose reaction is not
/// built; for a value of another shape than its guard's, for which the text has no code; and for a
/// limit that names one line twice. The spend on wakes is one line, whose clause holds both its
/// lines: a limit that sets it replaces both, so that one that states a line for a send alone
/// leaves no line for a day. [`Stop::Fault`] for a name of §6.7's
/// lines that the edge read no line for.
pub fn checks(
    made: &Made,
    lines: &[Limited],
    (author, owns): (Author, bool),
    at: Bookmark,
    now: Time,
) -> Result<Verdict, Stop> {
    if !owns {
        return Ok(refused("no_power", None));
    }
    let named: Vec<Name> = guards::names().map(|name| Name(name.into())).collect();
    if let Some(unknown) = lines
        .iter()
        .map(Limited::name)
        .find(|name| Guard::named(&name.0).is_none())
    {
        return Ok(missed("undeclared", nearest(unknown, &named)));
    }
    let mut facts = Vec::new();
    for (k, limited) in lines.iter().enumerate() {
        let Limited::Line { name, line } = limited else {
            return Err(Stop::Fault(Fault(
                "a line of §6.7 that the edge read no value for",
            )));
        };
        if lines.iter().take(k).any(|before| before.name() == name) {
            return Err(Stop::NotBuilt(NotBuilt(
                "a limit that names one line twice",
            )));
        }
        let guard = Guard::named(&name.0).ok_or(Stop::Fault(Fault("a name checked above")))?;
        let (Some(shape), Some(effect)) = (guards::shape(guard), guards::effect(guard)) else {
            return Err(Stop::NotBuilt(NotBuilt(
                "an owner's line that no admission reads: one by the clock",
            )));
        };
        if guards::shape_of(&line.bound) != shape {
            return Err(Stop::NotBuilt(NotBuilt(
                "an owner's line of another shape than its guard's, which the text gives no code",
            )));
        }
        facts.push(Fact::Clause(Clause {
            name: Name(guard.name().into()),
            scope: Scope::Space(made.space.clone()),
            layer: Layer::Charter,
            modal: Modal::MustNot,
            rollout: RolloutState::Enforce,
            reads: Reads::Line(line.clone()),
            effect,
        }));
    }
    Ok(admitted(
        entry(made, author, at, now, &[]),
        facts,
        Vec::new(),
        None,
    ))
}
