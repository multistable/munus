// SPDX-License-Identifier: Apache-2.0
//! The stages' own ids: what a stage finds that no rule of the house names,
//! each under the id its findings print.

use super::{Entry, Fix};

registered! {
    /// Names a stage's own id.
    Staged {
        /// `ast-grep`.
        AstGrep => Entry {
            id: "ast-grep",
            rule: "Every structural rule has a case that must fail and passes its cases, ast-grep starts only through `Invocation::parser` with the tool's own configuration, and no tracked file is one git ignores.",
            reason: "so that every scan reads the tree as the tool's rules say",
            fix: Fix::Said("Give the rule its case that must fail, start ast-grep through `Invocation::parser`, and remove a configuration or tracked file that makes it read the tree otherwise."),
            held: &["tools/xtask/src/rules/parser.rs", "tools/xtask/src/rules/structural.rs"],
            case: case!("parser/crate-yaml.txt"),
            shown: None,
        },
        /// `chart`.
        Chart => Entry {
            id: "chart",
            rule: "The chart renders each of its test values into one server whose pod drains, probes, stops and keeps its store as the server needs, with settings that `munus config check` passes, and its schema refuses each of its refused values.",
            reason: "so that a value or a template that the server or its pod would refuse is found before a cluster",
            fix: Fix::Said("Mend the template or the schema that the finding names, or the values under `charts/munus/ci/`."),
            held: &["tools/xtask/src/stages/chart/mod.rs", "tools/xtask/src/stages/chart/rendered.rs"],
            case: "tools/xtask/tests/chart/main.rs::values_the_schema_must_refuse_and_renders_are_a_finding",
            shown: None,
        },
        /// `ci`.
        Ci => Entry {
            id: "ci",
            rule: "Every workflow and action under `.github/` holds the shape `cargo xtask ci shape` states, and `.github/CODEOWNERS` covers every held path.",
            reason: "so that each decision of the workflow is code with tests",
            fix: Fix::Said("Write the step or the line as the finding says, or add the held path to `.github/CODEOWNERS` with its owners."),
            held: &["tools/xtask/src/ci/shape.rs", "tools/xtask/src/ci/held.rs"],
            case: "tools/xtask/tests/ci/held.rs::ci_shape_holds_the_code_owners_file_and_one_it_cannot_read_is_a_finding",
            shown: None,
        },
        /// `ci-ok`.
        CiOk => Entry {
            id: "ci-ok",
            rule: "The one required job is green only when every job the run is due succeeded.",
            reason: "because a job that did not run is not a success",
            fix: Fix::Said("Read the log of the job the finding names, mend what it reports, and run the workflow again."),
            held: &["tools/xtask/src/ci/verdict.rs"],
            case: "tools/xtask/tests/ci/main.rs::a_due_job_that_was_skipped_is_not_a_success",
            shown: None,
        },
        /// `clippy`.
        Clippy => Entry {
            id: "clippy",
            rule: "No `clippy.toml` or `.clippy.toml` lies below the root.",
            reason: "because one there replaces the root's for every crate below it",
            fix: Fix::Said("Remove it, and change the root's configuration, which its owner reviews."),
            held: &["tools/xtask/src/stages/clippy.rs", "tools/xtask/src/stages/mod.rs"],
            case: "tools/xtask/tests/verify/selection/switched.rs::a_configuration_of_the_lints_or_the_format_below_the_root_is_refused_wherever_it_lies",
            shown: None,
        },
        /// `deny`.
        Deny => Entry {
            id: "deny",
            rule: "The dependencies meet the policy of the root `deny.toml`, and no other configuration of cargo-deny weakens it.",
            reason: "so that no licence or source enters unseen",
            fix: Fix::Said("Remove the dependency or the configuration, or change the root `deny.toml`, which its owner reviews."),
            held: &["tools/xtask/src/stages/dependencies/deny.rs", "tools/xtask/src/stages/dependencies/deny/policy.rs"],
            case: case!("deny/deny-no-policy.txt"),
            shown: None,
        },
        /// `doctest`.
        Doctest => Entry {
            id: "doctest",
            rule: "Every example in the documentation runs and passes, and no manifest switches doc tests off.",
            reason: "so that an example says what the code does",
            fix: Fix::Said("Run `cargo test --doc --workspace` to read its output, and correct the example or the item."),
            held: &["tools/xtask/src/stages/doctest.rs", "tools/xtask/src/stages/nextest/switched.rs"],
            case: "tools/xtask/src/stages/doctest.rs::a_failed_doc_test_is_found_at_its_example",
            shown: None,
        },
        /// `docusaurus`.
        Docusaurus => Entry {
            id: "docusaurus",
            rule: "The portal builds from `docs/`, and every link and anchor of a page leads to a page that is there.",
            reason: "so that a reader of the portal never meets a dead link",
            fix: Fix::Said("Point the link at the present page or anchor, or restore the page it names."),
            held: &["tools/xtask/src/stages/pnpm/site/report.rs"],
            case: case!("site/link.txt"),
            shown: None,
        },
        /// `features`.
        Features => Entry {
            id: "features",
            rule: "No feature of a dependency is turned on by the tests alone.",
            reason: "so that the program built is the program tested",
            fix: Fix::Said("Turn the feature on for the crate itself, or take it out of the tests' dependencies."),
            held: &["tools/xtask/src/stages/dependencies/features.rs"],
            case: case!("features/features-test-only.txt"),
            shown: None,
        },
        /// `gen`.
        Gen => Entry {
            id: "gen",
            rule: "Every generated file is what its generator writes from the tree.",
            reason: "so that one command mends a stale one",
            fix: Fix::Said("Run `cargo xtask gen`, and keep what it writes in the change."),
            held: &["tools/xtask/src/gen/report.rs"],
            case: case!("gen/check-stale.txt"),
            shown: None,
        },
        /// `hook`.
        Hook => Entry {
            id: "hook",
            rule: "The guard before a shell command refuses the typed commands that the table of `tools/xtask/src/args/hook/shell.rs` lists, each as a finding at the page that states its rule.",
            reason: "so that a rule of landing binds at the moment its command is typed",
            fix: Fix::Said("Make the move that the finding names, and never another spelling of the command."),
            held: &["tools/xtask/src/args/hook/shell.rs"],
            case: "tools/xtask/tests/hook/shell.rs::each_of_the_four_refusals_gives_the_command_what_it_does_the_page_and_the_move",
            shown: None,
        },
        /// `jscpd`.
        Jscpd => Entry {
            id: "jscpd",
            rule: "A new exact copy of code outside each `tests/` folder fails, one the base holds does not, and a meant copy is marked in place with its reason.",
            reason: "so that pasted code never enters in silence",
            fix: Fix::Said("Take the copy into one function both use, or mark it with `// jscpd:ignore-start: <reason>` above and `// jscpd:ignore-end` below."),
            held: &["tools/xtask/src/stages/jscpd/report.rs"],
            case: case!("jscpd/jscpd-new.txt"),
            shown: None,
        },
        /// `known`.
        Known => Entry {
            id: "known",
            rule: "Every entry of `known.toml` matches a finding of `sizes`, `ast-grep`, `map` or `features` that the tree still gives, at the size it gives.",
            reason: "so that the list of known findings only shrinks",
            fix: Fix::Said("Remove the stale entry, or lower its `size` to what the tree holds."),
            held: &["tools/xtask/src/known/list.rs"],
            case: case!("known/known-size-slack.txt"),
            shown: None,
        },
        /// `land`.
        Land => Entry {
            id: "land",
            rule: "A pull request merges by `cargo xtask land` alone, once each check that the text of `tools/xtask/src/args/land.rs` tables has passed, in the table's order.",
            reason: "so that no step of landing rests on memory",
            fix: Fix::Said("Make the move that the finding names, and run `cargo xtask land` again."),
            held: &["tools/xtask/src/args/land.rs", "tools/xtask/src/args/land/github.rs"],
            case: "tools/xtask/tests/land/whose.rs::a_draft_is_refused_and_nothing_marks_it_ready",
            shown: None,
        },
        /// `map`.
        Map => Entry {
            id: "map",
            rule: "`crates/map.toml` is there and can be judged by: its rows and layers import only those below them.",
            reason: "so that the map lint has one table to judge by",
            fix: Fix::Said("Write `crates/map.toml` so that each row and layer imports only those below it."),
            held: &["tools/xtask/src/map/table.rs"],
            case: "tools/xtask/tests/verify/map.rs::a_missing_map_is_a_finding",
            shown: None,
        },
        /// `nextest`.
        Nextest => Entry {
            id: "nextest",
            rule: "Every test of the crates the change affects passes, and no manifest switches tests off.",
            reason: "so that a failing test stops the change",
            fix: Fix::Said("Run the test the finding names to read its output, and correct the test or the code."),
            held: &[
                "tools/xtask/src/stages/nextest.rs",
                "tools/xtask/src/stages/nextest/failed.rs",
                "tools/xtask/src/stages/nextest/switched.rs",
            ],
            case: "tools/xtask/src/stages/nextest/failed.rs::a_failed_test_is_found_where_it_panicked_with_what_it_said",
            shown: None,
        },
        /// `node`.
        Node => Entry {
            id: "node",
            rule: "Every test of a TypeScript member's suite runs and passes: none fails, is skipped, left to do, expected to fail or marked `only`, and each test of the source is a case of the report.",
            reason: "so that the oracle the code is tested against is itself tested",
            fix: Fix::Said("Run the test the finding names in its member's folder with `node --test`, and correct the test or the code."),
            held: &[
                "tools/xtask/src/stages/suites/node.rs",
                "tools/xtask/src/stages/suites/node/held.rs",
            ],
            case: "tools/xtask/tests/typescript/run.rs::a_failed_case_is_a_finding_at_the_line_of_its_file_where_it_threw",
            shown: None,
        },
        /// `oxlint`.
        Oxlint => Entry {
            id: "oxlint",
            rule: "Every diagnostic of oxlint's that names no rule, such as a disable directive that silences nothing, is a finding under this id.",
            reason: "so that what the linter says of its own is read, and printed under an id",
            fix: Fix::Said("Do as the finding's help says; where it gives none, run `node_modules/.bin/oxlint --config .oxlintrc.json --type-aware --format json --deny-warnings .` in the member's folder to read oxlint's whole report."),
            held: &["tools/xtask/src/stages/pnpm/typescript/report.rs"],
            case: "tools/xtask/tests/typescript/lint.rs::a_diagnostic_of_the_linter_under_no_rule_is_a_finding_under_oxlint",
            shown: None,
        },
        /// `package`.
        Package => Entry {
            id: "package",
            rule: "Every published package builds alone and holds what its consumer needs: a crate's holds `LICENSE` and `NOTICE`; the TypeScript member's packed tarball passes publint and attw, compiles in a consumer under default and strictest settings, and has no dependency at run time; a member outside `crates/` states `publish = false`.",
            reason: "so that the licence travels with each package, a consumer gets one that works, and no tool is published",
            fix: Fix::Said("Run `cargo xtask gen` for a crate's copies, or set `publish = false` on a tool; in the TypeScript member, run `node check.ts` and correct what it names."),
            held: &[
                "tools/xtask/src/stages/dependencies/package.rs",
                "tools/xtask/src/stages/pnpm/typescript/report.rs",
            ],
            case: case!("package/package-tool-published.txt"),
            shown: None,
        },
        /// `pnpm`.
        Pnpm => Entry {
            id: "pnpm",
            rule: "Each pnpm project has a lock file, which matches its `package.json` and the settings it gives, and pnpm reads every setting it is given.",
            reason: "so that a project builds from the packages and under the settings it names",
            fix: Fix::Said("Run `pnpm install` in the project's folder, and keep the lock in the change; name each setting where pnpm reads it."),
            held: &["tools/xtask/src/stages/pnpm/mod.rs"],
            case: case!("site/lockfile.txt"),
            shown: None,
        },
        /// `prettier`.
        Prettier => Entry {
            id: "prettier",
            rule: "Every file of a TypeScript member is laid out as Prettier lays it out under the member's `.prettierrc.json`, every option of which Prettier reads.",
            reason: "so that a diff shows only what changed",
            fix: Fix::Said("Run `node_modules/.bin/prettier --config .prettierrc.json --no-editorconfig --write .` in the member's folder, and keep what it writes."),
            held: &["tools/xtask/src/stages/pnpm/typescript/report.rs"],
            case: "tools/xtask/tests/typescript/lint.rs::a_file_the_formatter_would_change_is_a_finding_at_the_file",
            shown: None,
        },
        /// `pytest`.
        Pytest => Entry {
            id: "pytest",
            rule: "Every test of a model's suite runs and passes: none fails, is skipped, deselected or expected to fail, and the suite collects them all.",
            reason: "so that the oracle the code is tested against is itself tested",
            fix: Fix::Said("Run the test the finding names in its model's folder with `uv run pytest`, and correct the test or the model."),
            held: &["tools/xtask/src/stages/suites/pytest.rs", "tools/xtask/src/stages/suites/pytest/held.rs", "tools/xtask/src/stages/suites/pytest/expected.rs"],
            case: "tools/xtask/src/stages/suites/pytest.rs::a_failed_test_is_found_at_the_line_that_raised",
            shown: None,
        },
        /// `release`.
        Release => Entry {
            id: "release",
            rule: "The release's workflow, scripts and pages hold the forms the stage states: its grants, secrets, environments and steps, and its scripts' own sizes.",
            reason: "so that a release does only what it is meant to",
            fix: Fix::Said("Write the workflow, the script or the page as the finding says."),
            held: &["tools/xtask/src/release/mod.rs"],
            case: "tools/xtask/src/release/cases.rs::a_python_file_of_the_packaging_past_500_lines_is_a_finding",
            shown: None,
        },
        /// `replay`.
        Replay => Entry {
            id: "replay",
            rule: "Every vector of the kit is in its form and replays against the kernel's driver, every vector `spec/passed.txt` names passes, and a pass leaves it only when no vector holds its steps and a `Test-Change` trailer names its test; a name recorded again in place is held to its new steps, which the model's tests and the read of the change judge.",
            reason: "so that no pass ends unseen",
            fix: Fix::Said("Mend the kernel so that the vector passes again, name the vector that holds its steps, or record the vector again from the model."),
            held: &["tools/xtask/src/stages/replay.rs", "tools/xtask/src/stages/replay/judged.rs"],
            case: "tools/xtask/tests/verify/selection/floor.rs::a_pass_recorded_again_under_a_name_the_floor_does_not_name_is_a_finding_that_names_both",
            shown: None,
        },
        /// `reuse`.
        Reuse => Entry {
            id: "reuse",
            rule: "Every file states its licence and copyright: an SPDX line where it can carry a comment, `REUSE.toml` for the rest.",
            reason: "so that the licence travels with each file",
            fix: Fix::Said("Add the SPDX line at the top of the file, or a line for it in `REUSE.toml`."),
            held: &["tools/xtask/src/stages/reuse.rs"],
            case: "tools/xtask/src/stages/reuse.rs::each_line_of_the_report_is_a_finding",
            shown: None,
        },
        /// `rewrite`.
        Rewrite => Entry {
            id: "rewrite",
            rule: "No entry of the tree's cargo configuration sets `SNAPSHOTS`.",
            reason: "because a test that finds it writes again the files it compares with",
            fix: Fix::Said("Remove the entry, and run the test's own command with `SNAPSHOTS` set to write the files again."),
            held: &["tools/xtask/src/stages/nextest/rewrite.rs"],
            case: "tools/xtask/tests/verify/selection/rewrite.rs::an_entry_for_the_variable_in_the_tree_s_cargo_configuration_is_a_finding_and_no_test_starts",
            shown: None,
        },
        /// `rules`.
        Rules => Entry {
            id: "rules",
            rule: "The rules GitHub applies to `main` are those the repository expects.",
            reason: "so that no change reaches `main` round the required check",
            fix: Fix::Said("Give the ruleset for `main` the rule the finding names; the ruleset is the owner's to change."),
            held: &["tools/xtask/src/ci/rules.rs"],
            case: "tools/xtask/tests/ci/rules.rs::a_finding_of_the_rules_prints_under_their_id",
            shown: None,
        },
        /// `rustfmt`.
        Rustfmt => Entry {
            id: "rustfmt",
            rule: "Every Rust file is laid out as `rustfmt` lays it out, and no configuration of `rustfmt` lies below the root.",
            reason: "so that a diff shows only what changed",
            fix: Fix::Said("Run `cargo fmt --all`."),
            held: &["tools/xtask/src/stages/format.rs"],
            case: "tools/xtask/src/stages/format.rs::each_file_with_a_change_is_one_finding_at_its_first_change",
            shown: None,
        },
        /// `semantic`.
        Semantic => Entry {
            id: "semantic",
            rule: "Every rule of `.perch/rules/` states `gate: false` unless its owner approved it in `GATING`, and holds labelled cases of both labels under `.perch/cases/`, each one that perch asks the rule of; no root `perch.yaml` or `.env` changes what perch asks or where it sends its key.",
            reason: "so that no rule of the semantic tier is trusted on the model's own confidence",
            fix: Fix::Said("Give the rule `gate: false` and its cases, each a breach or a hold whose unit the rule covers, and remove a root `perch.yaml` or `.env`."),
            held: &["tools/xtask/src/args/semantic/rules.rs", "tools/xtask/src/args/semantic.rs"],
            case: "tools/xtask/tests/semantic/form.rs::a_rule_that_gates_or_lacks_a_label_of_case_is_a_finding_at_its_line",
            shown: None,
        },
        /// `uv`.
        Uv => Entry {
            id: "uv",
            rule: "A model's lock file matches its `pyproject.toml`.",
            reason: "so that a model's suite runs with the packages it names",
            fix: Fix::Said("Run `uv lock` in the model's folder, and keep the lock in the change."),
            held: &["tools/xtask/src/stages/suites/pytest.rs"],
            case: "tools/xtask/src/stages/suites/pytest.rs::a_lock_that_does_not_match_the_project_is_a_finding_at_the_lock",
            shown: None,
        },
    }
}
