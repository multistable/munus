// SPDX-License-Identifier: Apache-2.0
//! The fake machine's part of the chart: one file of test values, what helm
//! renders of it, as recorded from the tree's chart, and the server's check
//! passing the settings it renders.

use super::{Answer, exits};

/// The chart's file of test values that the fake lists, as the tree holds
/// it: helm is the fake's, and the stage reads the `PriorityClass` it names.
pub const VALUES: (&str, &str) = (
    "/r/charts/munus/ci/directory-values.yaml",
    include_str!("../../../../../charts/munus/ci/directory-values.yaml"),
);

/// What `helm template munus charts/munus -f charts/munus/ci/directory-values.yaml`
/// printed of the tree's chart.
pub const RENDERED: &str = include_str!("../cases/chart/rendered.txt");

/// What `munus config check` prints of settings it passes.
pub const PASSED: &str = r#"{"ok":true,"command":"config check","result":{"config":{"mode":"production","check":"passed"}},"next_actions":[]}"#;

/// What helm and the server answer on a clean machine.
pub fn answers() -> Vec<(&'static str, Answer)> {
    vec![
        ("helm version", exits(0, "v4.3.2")),
        ("helm template", exits(0, RENDERED)),
        ("config check --config", exits(0, PASSED)),
    ]
}
