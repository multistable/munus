// SPDX-License-Identifier: Apache-2.0
//! oxlint's type-aware linter, which oxlint starts itself: the stage gives it the one the member's
//! install linked, by its path, and never leaves oxlint to look one up elsewhere. Each output here
//! is what oxlint 1.96.0 with oxlint-tsgolint 7.0.2009 printed for a scratch member installed by
//! pnpm 12.26.0, offline, with the network refused, its folder made the fake's
//! (`cases/oxlint/`).

use xtask::finding::Exit;

use crate::fake::{exits, run, tool_lines};
use crate::lint::{found, member};
use crate::{Member, tree};

/// oxlint is given the install's type-aware linter by its path, and its type-aware finding stands.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the install linked each tool and
/// `tsgolint`; oxlint exits 1 with its report of a scratch member's `debugger` statement and
/// floating promise, as recorded with `OXLINT_TSGOLINT_PATH` set to the install's `tsgolint`.
///
/// Expected behavior:
/// - oxlint finds `OXLINT_TSGOLINT_PATH` set to `/r/sdk/typescript/node_modules/.bin/tsgolint`;
/// - the findings are the two of the report, `typescript(no-floating-promises)` among them.
#[test]
fn the_install_s_type_aware_linter_is_given_to_oxlint_by_its_path_and_its_finding_stands() {
    let fake = member().answering(
        "oxlint --config",
        exits(1, include_str!("cases/oxlint/found.txt")),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(
        fake.found("oxlint --config", "OXLINT_TSGOLINT_PATH"),
        [Some(
            "/r/sdk/typescript/node_modules/.bin/tsgolint".to_owned()
        )]
    );
    let lines = found(&run.out);
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(
        lines[1].starts_with("[typescript(no-floating-promises)] sdk/typescript/src/"),
        "{lines:#?}"
    );
}

/// A type-aware linter that the install did not link, or whose entry is a folder or names
/// nothing, is a failed tool: oxlint is never left to look one up elsewhere.
///
/// Scenario: in git, a change of the member's `src/index.ts`, which varies three ways: the
/// install linked no `tsgolint`; its `tsgolint` is a folder; its `tsgolint` is a link to nothing.
/// In the last two, oxlint, given that path, exits 1 with what it printed for it, as recorded,
/// the scratch member's folder made the fake's.
///
/// Expected behavior:
/// - with no link, oxlint does not run, and the one tool line names `oxlint-tsgolint` in the
///   member's `devDependencies`;
/// - with a folder or a link to nothing, the one tool line is oxlint's failure, quoting what it
///   printed of the path it was given;
/// - each exits 2 with no finding of the member's.
#[test]
fn a_type_aware_linter_not_linked_or_that_is_no_program_is_a_failed_tool() {
    let cases = [
        (
            None,
            "The install of `sdk/typescript` linked no `node_modules/.bin/tsgolint`: it did not bring `oxlint-tsgolint`",
        ),
        (
            Some(include_str!("cases/oxlint/tsgolint-folder.txt")),
            "`node_modules/.bin/oxlint` ended with code 1 and reported no finding. It printed: Failed to find type-aware linter executable: OXLINT_TSGOLINT_PATH points to directory",
        ),
        (
            Some(include_str!("cases/oxlint/tsgolint-dangling.txt")),
            "`node_modules/.bin/oxlint` ended with code 1 and reported no finding. It printed: Failed to find type-aware linter executable: OXLINT_TSGOLINT_PATH points to '/r/sdk/typescript/node_modules/.bin/tsgolint' which does not exist",
        ),
    ];
    for (printed, said) in cases {
        let fake = match printed {
            None => tree(
                "M\0sdk/typescript/src/index.ts\0",
                Member::Unlinked("tsgolint"),
            ),
            Some(printed) => member().answering("oxlint --config", exits(1, printed)),
        };

        let run = run("verify --fast", &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{said}");
        let lines = tool_lines(&run.err);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(
            lines[0].starts_with(&format!("tool `oxlint` failed: {said}")),
            "{lines:#?}"
        );
        assert_eq!(found(&run.out), Vec::<String>::new());
        assert_eq!(
            fake.lines("oxlint --config").len(),
            usize::from(printed.is_some())
        );
    }
}

/// The caller's own type-aware linter is not the one oxlint is given: the install's replaces it.
///
/// Scenario: in git, a change of the member's `src/index.ts`; the caller's environment sets
/// `OXLINT_TSGOLINT_PATH` to `/r/stub`, a program that would find nothing; oxlint answers with its
/// recorded report of a floating promise, as the install's linter finds it.
///
/// Expected behavior:
/// - oxlint finds `OXLINT_TSGOLINT_PATH` set to the install's `tsgolint`, not to `/r/stub`;
/// - the finding `typescript(no-floating-promises)` stands.
#[test]
fn the_caller_s_own_type_aware_linter_is_replaced_by_the_install_s() {
    let fake = member()
        .with_var("OXLINT_TSGOLINT_PATH", "/r/stub")
        .answering(
            "oxlint --config",
            exits(1, include_str!("cases/oxlint/found.txt")),
        );

    let run = run("verify --fast", &fake);

    assert_eq!(
        fake.found("oxlint --config", "OXLINT_TSGOLINT_PATH"),
        [Some(
            "/r/sdk/typescript/node_modules/.bin/tsgolint".to_owned()
        )]
    );
    assert!(
        found(&run.out)
            .iter()
            .any(|line| line.starts_with("[typescript(no-floating-promises)]")),
        "{:#?}",
        run.out
    );
}
