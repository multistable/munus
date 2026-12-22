// SPDX-License-Identifier: Apache-2.0
//! When a client's suite under `sdk/` runs: for a change under its own folder, as a model's does,
//! and for a change under `crates/`, whose wire's schemas its models are generated from and whose
//! program its tests call; a model's suite does not run for `crates/`. An example's suite under
//! `examples/` runs as a client's does, and also for a change under `docs/`, whose page it runs,
//! or under another example, which that page runs before or after it.

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::stage::{Decision, Stage};
use xtask::stages::suites::pytest::Pytest;

use crate::fake::Fake;

/// Returns whether the suite of `project` runs for a change of the one path `tracked`, as git
/// writes it; none where the fake does not answer `cargo metadata` or git.
fn runs(project: &str, tracked: &str) -> Option<bool> {
    let fake = Fake::clean().in_git(tracked, "");
    let mut context = Context::load(&fake).ok()?;
    context.change = changed::read(&fake, &context.root, &Base::Default).ok()?;
    Some(Pytest::new(project).decide(&context) == Decision::Run)
}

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
    let changes = [
        "M\0sdk/python/src/munus_client/client.py\0",
        "M\0crates/wire/schemas/act.v2.json\0",
        "M\0models/reference/kernel/world.py\0",
    ];

    let client: Vec<Option<bool>> = changes
        .iter()
        .map(|path| runs("sdk/python", path))
        .collect();
    let model: Vec<Option<bool>> = changes
        .iter()
        .map(|path| runs("models/reference", path))
        .collect();

    assert_eq!(client, [true, true, false].map(Some));
    assert_eq!(model, [false, false, true].map(Some));
}

/// An example's suite runs for its own folder, for `crates/`, for `docs/` and for another
/// example's folder; a client's not for `docs/` nor for an example.
///
/// Scenario: in git, a change of one path, which is what varies: a file of the example
/// `examples/a2a-client`, a file of the A2A edge under `crates/`, the page `docs/a2a.md`, a file
/// of the site, or a file of the example `examples/a2a-agent`; the stages of
/// `examples/a2a-client` and of `sdk/python` decide whether each runs.
///
/// Expected behavior:
/// - the example's suite runs for its own file, the edge's, the page and the other example's,
///   and not for the site's;
/// - the client's suite runs for the edge's file alone of these.
#[test]
fn an_example_s_suite_runs_for_its_folder_the_crates_and_the_docs() {
    let changes = [
        "M\0examples/a2a-client/client.py\0",
        "M\0crates/contexts/plane/api/api-a2a/src/card.rs\0",
        "M\0docs/a2a.md\0",
        "M\0site/package.json\0",
        "M\0examples/a2a-agent/agent.py\0",
    ];

    let example: Vec<Option<bool>> = changes
        .iter()
        .map(|path| runs("examples/a2a-client", path))
        .collect();
    let client: Vec<Option<bool>> = changes
        .iter()
        .map(|path| runs("sdk/python", path))
        .collect();

    assert_eq!(example, [true, true, true, false, true].map(Some));
    assert_eq!(client, [false, true, false, false, false].map(Some));
}
