// SPDX-License-Identifier: Apache-2.0
//! The rounds of an apply (§5; §8.1), as the kernel's hub asks of each act: every question each
//! round asks, of an apply whose plan passes and of one whose plan's pass fails.

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::Send;

use super::{made_plan, to};
use crate::saying::acts::AGENTS;
use crate::saying::world::World;
use crate::talk::{kinds, seat};

/// The kinds of the questions of each round of ana's apply, as `agent/ana`, of her plan `stated`.
fn rounds(stated: Send) -> Vec<String> {
    let mut world = World::new(&AGENTS, &[]);
    let digest = made_plan(&mut world, stated);
    kinds(&world.rounds("ana", Some(seat("agent", "ana")), Stated::Apply(digest)))
}

/// An apply whose plan passes asks, after its author's seat and the plan, what its pass reads all
/// at once, and then the doors and the cards at its addresses.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy`, and applies it as
/// `agent/ana` (§5: the pass looks up its addresses, and meets the guards, the caps and the doors;
/// §8.1).
///
/// Expected behavior:
/// - its rounds ask, in order: the principal; the entry under the apply's key; the chain, the role
///   and the holders of `agent/ana`, the revision, and the plan of `agent/ana` under the digest;
///   then the rules of a send, the id of its second task, its selection's digest, the repeats
///   guard's group at each address with the plan's gated act left out, the ids of its message and
///   its first task, and the holders of each address; then, for the registration at each address,
///   its door, its card and the seat it is keyed to.
#[test]
fn an_apply_whose_plan_passes_asks_its_pass_s_reads_and_then_the_doors() {
    assert_eq!(
        rounds(to(&["bo", "cy"], "x")),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Revision Plan",
            "Rules Made Digest Without Without Made Made Holders Holders",
            "Door Card Keyed Door Card Keyed",
        ]
    );
}

/// An apply whose plan's pass fails asks what its pass reads, and nothing after: the plan's end is
/// decided from what is known.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy` stating 2 copies, which a
/// selection does not take, and applies it as `agent/ana` (§4.7; §5: a pass that fails ends the
/// plan with its code).
///
/// Expected behavior:
/// - its rounds ask, in order: the principal; the entry under the apply's key; the chain, the role
///   and the holders of `agent/ana`, the revision, and the plan of `agent/ana` under the digest;
///   then the rules of a send, the repeats guard's group at each address with the plan's gated
///   act left out, the ids of its message and its first task, and the holders of each address;
///   and no more.
#[test]
fn an_apply_whose_plan_s_pass_fails_asks_nothing_after_its_pass_s_reads() {
    assert_eq!(
        rounds(Send {
            copies: 2,
            ..to(&["bo", "cy"], "x")
        }),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Revision Plan",
            "Rules Without Without Made Made Holders Holders",
        ]
    );
}
