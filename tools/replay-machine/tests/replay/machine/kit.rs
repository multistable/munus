// SPDX-License-Identifier: Apache-2.0
//! The kit through the machine: each vector of the floor `spec/passed.txt`, which the kernel's
//! driver passes (the stage `replay` of `cargo xtask verify` holds it), replayed through
//! `MachineDriver`. None fails but those [`KNOWN`] names, each as it says: each passes or stops as
//! not built, in its own words, so the machine's passes are among the kernel's. Which pass is held
//! both ways by [`MACHINE`], a file written the way the floor is: a vector it names that no longer
//! passes fails its part, and so does one that passes and that it does not name, until it is
//! written in. `SNAPSHOTS=overwrite cargo nextest run -p replay-machine machine::kit` writes it again from
//! the machine, on purpose; `cargo xtask verify` never does. The floor is replayed in [`PARTS`]
//! parts, the shares that `replay::floor::shares` gives by the vectors' sizes, so that each test is
//! quick; each vector but those [`KNOWN`] and [`LONG`] name is in one part. The journey of one
//! message from its send to its ending must pass.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use replay::driver::{Built, Fault};
use replay::floor;
use replay::form::{self, Vector};
use replay::replay::{Replayed, vector};

use super::MachineDriver;

mod held;
mod later;

/// The parts the floor is replayed in.
const PARTS: usize = 48;

/// The file that names each vector of the floor that passes through the machine, from the
/// workspace's root.
const MACHINE: &str = "spec/machine-passed.txt";

/// What [`MACHINE`] says above its names.
const HEADER: &str = "# SPDX-License-Identifier: Apache-2.0
# The vectors of `spec/passed.txt` that pass through the machine, the kit's second driver, one
# name a line, in the order of their names. `SNAPSHOTS=overwrite cargo nextest run -p
# replay-machine machine::kit` writes it; the tests of
# `tools/replay-machine/tests/replay/machine/kit.rs` hold each name to pass through the machine,
# and each vector of the floor that passes there to be named.
";

/// The vector the machine must pass, which a machine that stops it fails.
const MUST_PASS: [&str; 1] = [
    "test_deliberate_mistakes__test_the_same_scenario_without_the_mistake_is_clean_p2_an_ending_that_leaves_the_task_open_",
];

/// The vectors that fail through the machine, each at its line, for the reason it gives, as the
/// test that holds them says. A vector that passes here leaves this list.
///
/// - The unanswered wake's: the reference model's courier ends a wake at its fold's end with no
///   entry, and the store writes no step without one, so that the machine writes that end only
///   with the space's next pass that lands, and the read just after still finds the wake (row 237,
///   "a pass that only moves facts records no entry"; `machine/tests/machine/courier/wakes.rs`).
const KNOWN: [(&str, usize, &str); 1] = [(
    "test_wakes__test_an_unanswered_wake_is_retried_on_the_doors_schedule_within_its_fold_and_spends_the_budget_once",
    187,
    r#"expected 0 items, got ["task-1"]"#,
)];

/// The vectors of the floor too long to replay through the machine within the time a test may
/// take, each with its steps: the kernel's floor holds them, and the machine's own tests run their
/// kind through it: the doors' simulation (`machine/tests/machine/courier/doors.rs`), and a seat's
/// cap with tasks gated past it (`machine/tests/machine/courier/capped.rs`). The share's vector
/// sends 59 tasks to one seat, which the replayer reads again after each step. A vector that grows
/// past that time joins this list, and one replayed fast enough leaves it.
const LONG: [(&str, usize); 3] = [
    (
        "test_default_guards__test_a_share_of_a_cap_is_compared_exactly_with_no_rounding",
        68,
    ),
    (
        "test_door__test_a_bell_that_nobody_answers_is_charged_to_the_door_and_the_door_rings_again",
        968,
    ),
    (
        "test_door__test_an_unanswered_key_is_tried_again_after_a_minute_doubling_to_an_hour",
        2972,
    ),
];

/// The text of the file at `path`; none where it cannot be read.
fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The floor's file. Each file these tests read is joined to the crate's folder by a written
/// path, of the file or of the folder that holds it, so that `verify` sees that they read it, and
/// a change to it alone runs them; in a test, `TEST-028` refuses every other way, written as a
/// literal, that climbs out of the crate.
fn floor_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/passed.txt")
}

/// [`MACHINE`]'s file, joined as [`floor_file`] says.
fn machine_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/machine-passed.txt")
}

/// The folder of the kit's vectors, joined as [`floor_file`] says.
fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/vectors")
}

/// The names the floor holds, in its order.
fn floor() -> Vec<String> {
    floor::names(&text(&floor_file()))
        .into_iter()
        .map(|(_, name)| name)
        .collect()
}

/// The names [`MACHINE`] holds.
fn listed() -> BTreeSet<String> {
    floor::names(&text(&machine_file()))
        .into_iter()
        .map(|(_, name)| name)
        .collect()
}

/// Whether the run writes [`MACHINE`] again, as `SNAPSHOTS=overwrite` asks.
fn overwrite() -> bool {
    std::env::var("SNAPSHOTS").is_ok_and(|value| value == "overwrite")
}

/// The vector `name` of the kit.
fn kit(name: &str) -> Vector {
    form::read(&text(&vectors().join(format!("{name}.jsonl")))).unwrap()
}

/// Returns the floor's shares, as `floor::shares` gives them in [`PARTS`] parts by the vectors'
/// weights, of `names` but those [`KNOWN`] and [`LONG`] name.
fn shares(names: &[String]) -> Vec<Vec<String>> {
    let weighed: Vec<(String, usize)> = (names.iter())
        .filter(|name| !KNOWN.iter().any(|(known, _, _)| known == name))
        .filter(|name| !LONG.iter().any(|(long, _)| long == name))
        .map(|name| {
            let text = text(&vectors().join(format!("{name}.jsonl")));
            (name.clone(), floor::weight(&text))
        })
        .collect();
    floor::shares(&weighed, PARTS)
}

/// The names of the floor's part `part`, its share of [`shares`].
fn part(names: &[String], part: usize) -> Vec<String> {
    shares(names).into_iter().nth(part).unwrap_or_default()
}

/// What came of each vector of the floor's part `part` through the machine that breaks the kit: a
/// failure, a vector [`MACHINE`] names that no longer passes, or one that passes and that it does
/// not name, where the run does not write it again. None, where the part holds.
fn wrong(part: usize) -> Vec<String> {
    let names = floor();
    assert!(names.len() > 400, "the floor holds {} names", names.len());
    let listed = listed();
    let judged = !overwrite();
    let mut driver = MachineDriver::named(&format!("floor-{part}"));
    self::part(&names, part)
        .into_iter()
        .filter_map(|name| {
            let came = vector(&mut driver, &kit(&name));
            let written_in = listed.contains(&name);
            match came {
                failed @ Replayed::Failed { .. } => Some(format!("{name}: {failed:?}")),
                Replayed::Passed { .. } if judged && !written_in => Some(format!(
                    "{name} passes through the machine, and `{MACHINE}` does not name it: run `SNAPSHOTS=overwrite cargo nextest run -p replay-machine machine::kit`, and commit what it writes"
                )),
                stopped @ Replayed::OutOfScope { .. } if judged && written_in => Some(format!(
                    "{name} is named in `{MACHINE}`, and no longer passes through the machine: {stopped:?}"
                )),
                Replayed::Passed { .. } | Replayed::OutOfScope { .. } => None,
            }
        })
        .collect()
}

/// The floor's first part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's first share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_1_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(0), Vec::<String>::new());
}

/// The floor's second part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's second share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_2_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(1), Vec::<String>::new());
}

/// The floor's third part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's third share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_3_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(2), Vec::<String>::new());
}

/// The floor's fourth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's fourth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_4_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(3), Vec::<String>::new());
}

/// The floor's fifth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's fifth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_5_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(4), Vec::<String>::new());
}

/// The floor's sixth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's sixth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_6_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(5), Vec::<String>::new());
}

/// The floor's seventh part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's seventh share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_7_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(6), Vec::<String>::new());
}

/// The floor's eighth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's eighth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_8_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(7), Vec::<String>::new());
}

/// The floor's ninth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's ninth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_9_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(8), Vec::<String>::new());
}

/// The floor's tenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's tenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_10_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(9), Vec::<String>::new());
}

/// The floor's eleventh part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's eleventh share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_11_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(10), Vec::<String>::new());
}

/// The floor's twelfth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twelfth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_12_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(11), Vec::<String>::new());
}

/// The floor's thirteenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's thirteenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_13_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(12), Vec::<String>::new());
}

/// The floor's fourteenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's fourteenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_14_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(13), Vec::<String>::new());
}

/// The floor's fifteenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's fifteenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_15_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(14), Vec::<String>::new());
}

/// The floor's sixteenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's sixteenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_16_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(15), Vec::<String>::new());
}

/// The floor's seventeenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's seventeenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_17_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(16), Vec::<String>::new());
}

/// The floor's eighteenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's eighteenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_18_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(17), Vec::<String>::new());
}

/// The floor's nineteenth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's nineteenth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_19_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(18), Vec::<String>::new());
}

/// The floor's twentieth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twentieth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_20_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(19), Vec::<String>::new());
}

/// The floor's twenty-first part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-first share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_21_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(20), Vec::<String>::new());
}

/// The floor's twenty-second part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-second share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_22_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(21), Vec::<String>::new());
}

/// The floor's twenty-third part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-third share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_23_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(22), Vec::<String>::new());
}

/// The floor's twenty-fourth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-fourth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_24_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(23), Vec::<String>::new());
}

/// The floor's twenty-fifth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-fifth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_25_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(24), Vec::<String>::new());
}

/// The floor's twenty-sixth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-sixth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_26_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(25), Vec::<String>::new());
}

/// The floor's twenty-seventh part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-seventh share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_27_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(26), Vec::<String>::new());
}

/// The floor's twenty-eighth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-eighth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_28_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(27), Vec::<String>::new());
}

/// The floor's twenty-ninth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's twenty-ninth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_29_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(28), Vec::<String>::new());
}

/// The floor's thirtieth part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's thirtieth share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_30_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(29), Vec::<String>::new());
}

/// The floor's thirty-first part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's thirty-first share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_31_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(30), Vec::<String>::new());
}

/// The floor's thirty-second part through the machine fails nothing, and passes what [`MACHINE`] names.
///
/// Scenario: the vectors of the floor's thirty-second share, as `floor::shares` parts `spec/passed.txt`
/// by the vectors' sizes, each replayed through the machine, but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks;
/// - each that passes is named in [`MACHINE`], and each that it names passes.
#[test]
fn the_floor_s_part_32_through_the_machine_fails_nothing_and_passes_what_is_named() {
    assert_eq!(wrong(31), Vec::<String>::new());
}

/// The parts hold every vector of the floor once, but those [`KNOWN`] and [`LONG`] name, which
/// none holds.
///
/// Scenario: the floor's names, in [`PARTS`] shares as `floor::shares` gives them by the
/// vectors' weights, of all but those [`KNOWN`] and [`LONG`] name.
///
/// Expected behavior:
/// - there are [`PARTS`] shares, none empty;
/// - together with those [`KNOWN`] and [`LONG`] name, they hold each name of the floor once, and
///   no other.
#[test]
fn the_parts_hold_each_vector_of_the_floor_once_but_the_known_and_the_long() {
    let names = floor();
    let shares = shares(&names);
    let set_aside = (KNOWN.iter().map(|(name, _, _)| (*name).to_owned()))
        .chain(LONG.iter().map(|(name, _)| (*name).to_owned()));
    let mut held: Vec<String> = shares.iter().flatten().cloned().chain(set_aside).collect();
    let mut floored = names;
    held.sort();
    floored.sort();

    assert_eq!(shares.len(), PARTS);
    assert!(shares.iter().all(|share| !share.is_empty()));
    assert_eq!(held, floored);
}

/// The vectors of the floor that fail through the machine fail as [`KNOWN`] says.
///
/// Scenario: each vector [`KNOWN`] names, which the floor holds, replayed through the machine.
///
/// Expected behavior:
/// - each fails at its line, for the reason [`KNOWN`] gives;
/// - so a vector that passes leaves the list, and none leaves it in silence.
#[test]
fn the_vectors_known_to_fail_through_the_machine_fail_at_their_step() {
    let names = floor();
    let mut driver = MachineDriver::named("known");
    for (name, line, why) in KNOWN {
        assert!(names.iter().any(|named| named == name), "{name}");
        let Replayed::Failed { line: at, mismatch } = vector(&mut driver, &kit(name)) else {
            panic!("{name} does not fail");
        };
        assert_eq!((at, mismatch.why.as_str()), (line, why), "{name}");
    }
}

/// The journey of one message, from its send to its ending, passes through the machine.
///
/// Scenario: the vector of the floor in which the owner declares `agent`, three principals take a
/// seat each, one sends to another, who takes and answers it, and the plane ends the task,
/// replayed through the machine.
///
/// Expected behavior:
/// - it passes, at every one of its steps.
#[test]
fn the_journey_of_one_message_passes_through_the_machine() {
    let journey = kit(MUST_PASS[0]);
    let steps = journey.steps.len();

    let came = vector(&mut MachineDriver::named("journey"), &journey);

    assert!(steps > 4, "{steps}");
    assert_eq!(came, Replayed::Passed { steps });
}

/// [`MACHINE`] names only vectors of the floor, once each, in the order of their names, under its
/// header; written again from the machine where the run is asked to (`SNAPSHOTS=overwrite`).
///
/// Scenario: the file as the tree holds it, beside the floor; or, where `SNAPSHOTS` is
/// `overwrite`, each vector of the floor replayed through the machine, and the file written from
/// those that pass.
///
/// Expected behavior:
/// - the file opens with its header, and then names, one a line: no blank line, comment or
///   second word among them;
/// - its names are in order, none twice, each a vector of the floor that [`KNOWN`] does not name;
/// - the file read and written is [`MACHINE`].
#[test]
fn the_machine_s_file_names_vectors_of_the_floor_in_order_under_its_header() {
    let names = floor();
    if overwrite() {
        let mut driver = MachineDriver::named("written");
        let passed: BTreeSet<String> = (0..PARTS)
            .flat_map(|at| part(&names, at))
            .filter(|name| matches!(vector(&mut driver, &kit(name)), Replayed::Passed { .. }))
            .collect();
        let mut written = HEADER.to_owned();
        for name in &passed {
            written.push_str(name);
            written.push('\n');
        }
        std::fs::write(machine_file(), written).unwrap();
    }
    assert!(
        machine_file().ends_with(MACHINE),
        "{}",
        machine_file().display()
    );
    let contents = text(&machine_file());
    let held: Vec<String> = contents
        .strip_prefix(HEADER)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();

    let mut ordered = held.clone();
    ordered.sort();
    ordered.dedup();
    assert!(contents.starts_with(HEADER), "{MACHINE} opens otherwise");
    let unlike: Vec<&String> = held
        .iter()
        .filter(|line| {
            line.starts_with('#') || line.split_whitespace().collect::<Vec<_>>() != [line.as_str()]
        })
        .collect();
    assert_eq!(
        unlike,
        Vec::<&String>::new(),
        "{MACHINE} holds a line that is no name"
    );
    assert_eq!(held, ordered);
    let strays: Vec<&String> = held
        .iter()
        .filter(|name| !names.contains(name) || KNOWN.iter().any(|(known, _, _)| known == *name))
        .collect();
    assert_eq!(strays, Vec::<&String>::new());
}

/// A refusal by the store fails the vector, and never stops it as not built; only what the
/// machine has not built stops it.
///
/// Scenario: the driver's answer, for the step `act send`, to the machine's refusal by the store
/// (`id_recorded`), to its answer that a commit may or may not have landed, to a fault, and to a
/// check it has not built.
///
/// Expected behavior:
/// - the store's refusal, the unsure commit and the fault are each a fault of the step, naming it;
/// - the check not built is a stop, in the machine's words.
#[test]
fn a_refusal_by_the_store_fails_the_vector_and_never_stops_it() {
    let came = |failed: machine::Failed| super::stopped::<()>("act send", failed);

    assert_eq!(
        [
            came(machine::Failed::Store(store::Error::IdRecorded)),
            came(machine::Failed::Unsure(store::Error::Unavailable)),
            came(machine::Failed::Fault("x".to_owned())),
            came(machine::Failed::NotBuilt("a digest".to_owned())),
        ],
        [
            Err(Fault("act send: Store(IdRecorded)".to_owned())),
            Err(Fault("act send: Unsure(Unavailable)".to_owned())),
            Err(Fault("act send: Fault(\"x\")".to_owned())),
            Ok(Built::NotBuilt("act send: a digest".to_owned())),
        ]
    );
}

/// A check that refuses, and a store put back under the machine, stop the vector, as a check not
/// built does, in their own words, whatever the case and however the wire words it: the machine
/// wrote nothing and counted nothing, so the vector neither passes nor fails (§13).
///
/// Scenario: the driver's answer, for the step `act take`, to the machine's stop at a lookup that
/// missed a task, at a seat not written `<role>/<key>`, at a take of a seat made as `owner`, at
/// that take worded `not_holder` as the wire answers it, and at a store put back under the machine.
///
/// Expected behavior:
/// - each is a stop, in the machine's words.
#[test]
fn a_refusal_the_plane_has_not_built_stops_the_vector_as_not_built() {
    let came = |case: machine::Case, words: &str| {
        super::stopped::<()>(
            "act take",
            machine::Failed::Refuses(machine::Refuses::new(case, words.to_owned())),
        )
    };
    let worded = machine::Refuses::new(machine::Case::Owner, "a take".to_owned()).of(None);

    assert_eq!(
        [
            came(machine::Case::Task, "a task"),
            came(machine::Case::Form, "a seat"),
            came(machine::Case::Owner, "a take"),
            super::stopped::<()>("act take", machine::Failed::Refuses(worded)),
            super::stopped::<()>("act take", machine::Failed::PutBack("a store".to_owned())),
        ],
        [
            Ok(Built::NotBuilt("act take: a task".to_owned())),
            Ok(Built::NotBuilt("act take: a seat".to_owned())),
            Ok(Built::NotBuilt("act take: a take".to_owned())),
            Ok(Built::NotBuilt("act take: a take".to_owned())),
            Ok(Built::NotBuilt("act take: a store".to_owned())),
        ]
    );
}
