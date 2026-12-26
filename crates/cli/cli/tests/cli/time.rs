// SPDX-License-Identifier: Apache-2.0
//! The time limit on the system's own clock: a leaf made slow is refused
//! `timed_out` once its limit of one second has passed, and not before.

use munus_cli::{Command, Ran, Settings, SystemClock, Tree};
use serde_json::{Map, Value};
use wire::{Leaf, Path, Refusal};

/// Takes no word.
#[expect(
    clippy::unnecessary_wraps,
    reason = "its signature is `munus_cli::Resolve`'s, which a leaf that refuses words needs"
)]
fn nothing(_: &Leaf, _: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    Ok(Map::new())
}

/// Never finishes.
fn slow(_: &Tree, _: Map<String, Value>) -> Ran {
    loop {
        std::thread::park();
    }
}

/// A slow leaf is refused at its time limit on the system's own clock, and not before.
///
/// Scenario: the program's tree with one more leaf, `slow`, which never finishes and whose
/// time limit is one second; the line `slow`, with no variable set, under `SystemClock`.
///
/// Expected behavior:
/// - the output refuses `timed_out`;
/// - its first next action is the literal retry, `munus slow`;
/// - its exit class is 7;
/// - the answer came after at least one second and less than two.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "this test measures the time limit on the system's own clock"
)]
fn a_slow_leaf_is_refused_at_its_limit_on_the_system_s_clock() {
    let tree = munus_cli::tree().unwrap();
    let mut leaf = tree.command("describe").unwrap().leaf().clone();
    leaf.path = Path::new("slow").unwrap();
    leaf.timeout_seconds = Some(std::num::NonZeroU32::MIN);
    let mut commands = tree.commands().to_vec();
    commands.push(Command::new(leaf, nothing, slow));
    let started = std::time::Instant::now();
    let answered = munus_cli::answer(
        &Tree::new(commands),
        &["slow".to_owned()],
        &Settings::default(),
        &SystemClock,
    )
    .unwrap();
    let waited = started.elapsed();
    let line = serde_json::to_value(answered.output()).unwrap();
    assert_eq!(line["error"]["reason"], "timed_out");
    assert_eq!(line["next_actions"][0]["command"], "munus slow");
    assert_eq!(answered.output().exit_class().number(), 7);
    assert!(
        waited.as_secs_f64() >= 1.0 && waited.as_secs_f64() < 2.0,
        "{waited:?}"
    );
}
