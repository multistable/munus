// SPDX-License-Identifier: Apache-2.0
//! The tree's own `.perch/`, read from the repository as it stands: no rule
//! gates, each states its floor, and each holds cases of both labels in their
//! form. The folder and the root's files that stop perch are each joined to
//! the crate's folder by a written path, so that `verify` sees these tests
//! read them, and a change to one alone runs them.

use std::path::Path;

use xtask::args::semantic::GATING;
use xtask::args::semantic::rules::{BLOCKERS, Label, read};
use xtask::system::{OsSystem, System};

/// The rules the tree holds, by name.
const RULES: [&str; 3] = [
    "comment-says-why",
    "test-scenario-matches-body",
    "tools-never-says",
];

/// The tree's rules each report and state their floor, and each holds cases of both labels.
///
/// Scenario: the repository's `.perch/` as committed, read as the tier reads
/// it, with no rule approved to gate.
///
/// Expected behavior:
/// - `GATING` names no rule;
/// - the tree's `.perch/` gives no finding, and no root file stops perch,
///   neither of the two the tier names, each read by its written path;
/// - it holds the three rules `comment-says-why`,
///   `test-scenario-matches-body` and `tools-never-says`, none of which
///   gates;
/// - each rule's file states `gate: false` and `min: 70`;
/// - each rule holds at least one breach and one hold.
#[test]
fn the_tree_s_rules_each_report_and_state_their_floor_and_hold_both_labels() {
    let perch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.perch");
    let blockers = [
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../perch.yaml"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.env"),
    ];

    let tree = read(&perch, &OsSystem::default(), &GATING);

    assert_eq!(GATING, [""; 0]);
    assert_eq!(tree.findings, Vec::new());
    assert!(!tree.blocked);
    assert_eq!(blockers.len(), BLOCKERS.len());
    for (blocker, named) in blockers.iter().zip(BLOCKERS) {
        assert!(blocker.ends_with(named), "{}", blocker.display());
        assert!(!blocker.exists(), "{}", blocker.display());
    }
    let names: Vec<&str> = tree.rules.iter().map(|rule| rule.name.as_str()).collect();
    assert_eq!(names, RULES);
    for rule in &tree.rules {
        assert!(!rule.gates, "{}", rule.name);
        let inside = rule.file.strip_prefix(".perch/").unwrap_or(&rule.file);
        let text = OsSystem::default()
            .read(&perch.join(inside))
            .unwrap_or_default();
        let stated: Vec<&str> = text.lines().map(str::trim).collect();
        assert!(stated.contains(&"gate: false"), "{}", rule.file);
        assert!(stated.contains(&"min: 70"), "{}", rule.file);
        let cases = tree.cases_of(&rule.name);
        for label in [Label::Breach, Label::Holds] {
            assert!(
                cases.iter().any(|case| case.label == label),
                "{} {label:?}",
                rule.name
            );
        }
    }
}
