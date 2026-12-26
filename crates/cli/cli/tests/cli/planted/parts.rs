// SPDX-License-Identifier: Apache-2.0
//! The census of the program's tree in its parts, each a test of its own, so that each takes a
//! share of the time: a part for each leaf whose census alone is long, and the other leaves dealt
//! over the rest; and a test that the parts take each leaf once, and that each has its test.

use munus_cli::Tree;

use super::Failed;
use crate::census::{CHECKS, census_read};

/// The parts the census of the program's tree runs in, each a test of its own, so that each takes
/// a share of the time: one for each leaf of [`ALONE`], then the others.
const PARTS: usize = 12;

/// The leaves whose census alone takes as long as that of three others or more, each a part of
/// its own, in order, so that no part holds two of them: `send` and `describe`, whose lines offer
/// the most next actions to run back, then `rule` and `register`.
const ALONE: [&str; 4] = ["send", "describe", "rule", "register"];

/// Whether the leaf at `path` is in the census's part `part` of `tree`: a leaf of [`ALONE`] in
/// the part of its place there; another where its place among the other leaves, in the tree's
/// order, is `part` past a multiple of the parts left, counted from the first after them.
fn in_part(tree: &Tree, path: &str, part: usize) -> bool {
    if let Some(place) = ALONE.iter().position(|alone| *alone == path) {
        return place == part;
    }
    (tree.commands().iter())
        .map(|command| command.leaf().path.as_str())
        .filter(|leaf| !ALONE.contains(leaf))
        .position(|leaf| leaf == path)
        .is_some_and(|place| place % (PARTS - ALONE.len()) + ALONE.len() == part)
}

/// The fewest refusals the check `answers` reads in each part of the census: one, so that a census
/// whose lines it cannot read fails, and does not pass on none, while the parts, dealt by
/// position, may take any share of the leaves that refuse.
const REFUSALS_READ: usize = 1;

/// Returns what the census finds of the program's tree's part `part`, in a world of the test's
/// own whose plane answers a take with no server, run through the outermost writer, `cli::run`;
/// an error where the check `answers` read fewer than [`REFUSALS_READ`] refusals in it.
fn census_part(part: usize) -> Result<Vec<crate::census::Finding>, Failed> {
    let tree = crate::sessions::census_tree()?;
    let (findings, read) = census_read(&tree, |path| in_part(&tree, path, part));
    if read < REFUSALS_READ {
        return Err(format!(
            "the check `answers` read {read} refusals in the census's part {part}, fewer than {REFUSALS_READ}"
        )
        .into());
    }
    Ok(findings)
}

/// The census's parts take each leaf of the program's tree once, each leaf of [`ALONE`] in a part
/// of its own, and the census has sixteen checks: so that the parts, each finding nothing, are
/// the whole census finding nothing.
///
/// Scenario: the program's tree, each of its leaves read against each of the [`PARTS`] parts.
///
/// Expected behavior:
/// - each leaf is in one part, and no other;
/// - each part holds a leaf;
/// - each leaf of [`ALONE`] is a leaf of the tree, and the only leaf of its part;
/// - each part is run by one test of this file, which this file's text names once;
/// - the census has seventeen checks.
#[test]
fn the_census_s_parts_take_each_leaf_of_the_program_once() -> Result<(), Failed> {
    let tree = crate::sessions::census_tree()?;
    let paths: Vec<&str> = (tree.commands().iter())
        .map(|command| command.leaf().path.as_str())
        .collect();

    for path in &paths {
        let parts = (0..PARTS)
            .filter(|part| in_part(&tree, path, *part))
            .count();
        assert_eq!(parts, 1, "{path}");
    }
    for part in 0..PARTS {
        assert!(
            paths.iter().any(|path| in_part(&tree, path, part)),
            "{part}"
        );
    }
    for (part, alone) in ALONE.iter().enumerate() {
        let held: Vec<&&str> = (paths.iter())
            .filter(|path| in_part(&tree, path, part))
            .collect();
        assert_eq!(held, [alone], "{part}");
    }
    let text = include_str!("parts.rs");
    for part in 0..PARTS {
        let named = text.matches(&format!("census_part({part})?")).count();
        assert_eq!(named, 1, "{part}");
    }
    assert_eq!(CHECKS.len(), 17);
    Ok(())
}

/// The first part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its first part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_first_part() -> Result<(), Failed> {
    let findings = census_part(0)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The second part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its second part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_second_part() -> Result<(), Failed> {
    let findings = census_part(1)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The third part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its third part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_third_part() -> Result<(), Failed> {
    let findings = census_part(2)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The fourth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its fourth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_fourth_part() -> Result<(), Failed> {
    let findings = census_part(3)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The fifth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its fifth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_fifth_part() -> Result<(), Failed> {
    let findings = census_part(4)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The sixth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its sixth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_sixth_part() -> Result<(), Failed> {
    let findings = census_part(5)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The seventh part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its seventh part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_seventh_part() -> Result<(), Failed> {
    let findings = census_part(6)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The eighth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its eighth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_eighth_part() -> Result<(), Failed> {
    let findings = census_part(7)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The ninth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its ninth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_ninth_part() -> Result<(), Failed> {
    let findings = census_part(8)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The tenth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its tenth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_tenth_part() -> Result<(), Failed> {
    let findings = census_part(9)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The eleventh part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its eleventh part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_eleventh_part() -> Result<(), Failed> {
    let findings = census_part(10)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}

/// The twelfth part of the program's tree passes every check of the census.
///
/// Scenario: the census of the leaves of the program's tree in its twelfth part, as [`in_part`] deals
/// them, in a world of the test's own whose plane answers a take with no server, run through the
/// outermost writer, `cli::run`.
///
/// Expected behavior:
/// - the census finds nothing of them.
/// - its check `answers` reads at least [`REFUSALS_READ`] refusals, so it does not pass on none.
#[test]
fn the_program_s_tree_passes_every_check_in_its_twelfth_part() -> Result<(), Failed> {
    let findings = census_part(11)?;
    assert!(findings.is_empty(), "{findings:#?}");
    Ok(())
}
