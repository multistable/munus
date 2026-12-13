// SPDX-License-Identifier: Apache-2.0
//! When a client's suite under `sdk/` runs: for a change under its own folder, as a model's does,
//! and for a change under `crates/`, whose wire's schemas its models are generated from and whose
//! program its tests call; a model's suite does not run for `crates/`.

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::stage::{Decision, Stage};
use xtask::stages::pytest::Pytest;

use crate::fake::Fake;

/// A client's suite runs for its own folder and for `crates/`; a model's for its own folder
/// alone.
///
/// Scenario: in git, a change of one path, which is what varies: a file of the client
/// `sdk/python`, a schema of the wire under `crates/`, or a file of the model `models/reference`;
/// the stages of `sdk/python` and of `models/reference` decide whether each runs.
///
/// Expected behavior:
/// - the client's suite runs for its own file and for the wire's schema, and not for the model's
///   file;
/// - the model's suite runs for its own file alone.
#[test]
fn a_client_s_suite_runs_for_its_folder_and_for_the_crates_and_a_model_s_for_its_own_alone() {
    let runs = |project: &str, tracked: &str| {
        let fake = Fake::clean().in_git(tracked, "");
        let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
        context.change =
            changed::read(&fake, &context.root, &Base::Default).expect("the fake answers git");
        Pytest::new(project).decide(&context) == Decision::Run
    };
    let changes = [
        "M\0sdk/python/src/munus_client/client.py\0",
        "M\0crates/wire/schemas/act.v2.json\0",
        "M\0models/reference/kernel/world.py\0",
    ];

    let client: Vec<bool> = changes
        .iter()
        .map(|path| runs("sdk/python", path))
        .collect();
    let model: Vec<bool> = changes
        .iter()
        .map(|path| runs("models/reference", path))
        .collect();

    assert_eq!(client, [true, true, false]);
    assert_eq!(model, [false, false, true]);
}
