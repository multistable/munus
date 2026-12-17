// SPDX-License-Identifier: Apache-2.0
//! A download that can read what a job beside it uploads, planted in the
//! tree's own workflow: `attest`'s one download of every artefact, as
//! 0.1.0-alpha.5 made it, while its other entries upload their bundles.

use super::{RECORD, in_job, planted};
use crate::found;

/// The five downloads of `attest`, as the tree holds them.
const NAMED: &str =
    "      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          pattern: platform-*
          path: artefacts
          merge-multiple: true
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: crates
          path: artefacts
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: client
          path: artefacts
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: chooser
          path: artefacts
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: boms
          path: artefacts
";

/// `attest`'s one download of every artefact of the run.
const EVERY: &str =
    "      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          path: artefacts
          merge-multiple: true
";

/// `attest` downloading every artefact of the run, while its other entries
/// upload their bundles, is a finding of the stage whatever the record holds.
///
/// Scenario: the tree's release files, with `attest`'s five downloads by name
/// replaced by the one download of every artefact that it made in
/// 0.1.0-alpha.5, whose publishing run failed there; judged with the record
/// of the held jobs as it is, and without the record's own findings, which
/// are all that writing the record again changes.
///
/// Expected behavior:
/// - the stage runs with no tool failure;
/// - in both modes, a finding says that `attest` may download an artefact
///   that `attest` uploads beside it, as another entry of its matrix.
#[test]
fn attest_downloading_every_artefact_beside_its_own_bundles_is_a_finding() {
    let words = "The job `attest` may download an artefact that `attest` uploads beside it, as another entry of its matrix";

    let all = found(&planted(&in_job("attest", NAMED, EVERY)));
    let beyond: Vec<&String> = all.iter().filter(|line| !line.contains(RECORD)).collect();

    assert!(all.iter().any(|line| line.contains(words)), "{all:?}");
    assert!(beyond.iter().any(|line| line.contains(words)), "{beyond:?}");
}
