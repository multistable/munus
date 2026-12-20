// SPDX-License-Identifier: Apache-2.0
//! Node and pnpm at their pins in the workflows: `ci pins` prints both, and
//! Node's floor, from the tool's table of pins, and a setup of Node takes its
//! version from a step's output alone.

use std::path::PathBuf;

use xtask::ci::{Ask, lines};
use xtask::context::Context;

use crate::shape::{holds, planted};
use crate::{Files, fixed_instant};

/// What `cargo metadata --no-deps` prints of a tree whose tool pins uv, Node,
/// pnpm and Node's floor.
const METADATA: &str = r#"{"packages":[{"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","metadata":{"pins":{"uv":"0.13.6","node":"26.15.1","pnpm":"12.26.0","node-floor":"22.24.0"}}}],"workspace_root":"/r","target_directory":"/r/target","version":1}"#;

/// The tool's manifest, as far as `ci pins` reads it: the checksums of uv's
/// and pnpm's archives.
const MANIFEST: &str = "[package.metadata.checksums]\nuv = \"sha256:f29c3e94ffabd7e6f3ba521dba169a9b7ec12100bf3257087f0f24f6123f3645\"\npnpm = \"sha256:1b27412c9d86763b5722a6e563c34f894e9ddcfa8f613d8778a476633b4e4402\"\n";

/// The setup of Node in the job `verify`, as committed: its version from the
/// step that reads the pins.
const FROM_THE_PINS: &str = "          node-version: ${{ steps.pins.outputs.node }}\n";

/// `ci pins` prints Node's pin, pnpm's and Node's floor from the tool's table,
/// then the checksums.
///
/// Scenario: a tree whose tool's table pins uv at 0.13.6, Node at 26.15.1, pnpm
/// at 12.26.0 and Node's floor at 22.24.0, and whose manifest holds the
/// checksums of uv's and pnpm's archives; no `site/package.json` stands.
///
/// Expected behavior:
/// - it prints, in order, `uv=0.13.6`, `node=26.15.1`, `pnpm=12.26.0` and
///   `node-floor=22.24.0`, then uv's checksum and pnpm's, and nothing else.
#[test]
fn ci_pins_prints_node_pnpm_and_node_floor_from_the_table() {
    let files = Files {
        files: vec![(
            PathBuf::from("/r/tools/xtask/Cargo.toml"),
            MANIFEST.to_owned(),
        )],
        clock: fixed_instant(),
    };

    let printed = Context::from_metadata(METADATA, "cargo")
        .map(|context| lines(&Ask::Pins, &context, &files));

    assert_eq!(
        printed,
        Ok(Ok(vec![
            "uv=0.13.6".to_owned(),
            "node=26.15.1".to_owned(),
            "pnpm=12.26.0".to_owned(),
            "node-floor=22.24.0".to_owned(),
            "uv-sha256=f29c3e94ffabd7e6f3ba521dba169a9b7ec12100bf3257087f0f24f6123f3645".to_owned(),
            "pnpm-sha256=1b27412c9d86763b5722a6e563c34f894e9ddcfa8f613d8778a476633b4e4402"
                .to_owned(),
        ]))
    );
}

/// A setup of Node that reads a file, states its own version or none is found,
/// and one given a step's output is not.
///
/// Scenario: the repository's workflow, its setup of Node given, in place of
/// the pins' output, what varies: `node-version-file: site/package.json`;
/// nothing; `node-version: "26"`; the pins' output and
/// `node-version-file: .nvmrc` beside it; an expression that opens with the
/// pins' output and gives `'20'`; and the output of another step, as the
/// release's jobs give theirs.
///
/// Expected behavior:
/// - each of the first five gives one finding, that the setup of Node is not
///   given its version by a step's output alone;
/// - the other step's output gives none.
#[test]
fn a_setup_of_node_that_reads_a_file_or_states_no_version_is_refused() {
    for given in [
        "          node-version-file: site/package.json\n",
        "",
        "          node-version: \"26\"\n",
        "          node-version: ${{ steps.pins.outputs.node }}\n          node-version-file: .nvmrc\n",
        "          node-version: ${{ steps.pins.outputs.node && '20' }}\n",
    ] {
        let found = planted(FROM_THE_PINS, given);

        assert_eq!(found.len(), 1, "{given:?}: {found:?}");
        assert!(
            holds(
                &found,
                "The setup of Node is not given its version by a step's output alone"
            ),
            "{found:?}"
        );
    }
    let released = planted(
        FROM_THE_PINS,
        "          node-version: ${{ steps.node.outputs.version }}\n",
    );
    assert_eq!(released, Vec::<String>::new());
}
