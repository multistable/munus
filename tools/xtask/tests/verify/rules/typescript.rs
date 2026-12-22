// SPDX-License-Identifier: Apache-2.0
//! `TEST-005` and `LINTS-002` in a TypeScript member, which the stage
//! `ast-grep` reads beside the crates. `cases/typescript/house.txt` holds two
//! test files of the member, what ast-grep 0.51.3 printed for each command of
//! the stage over a scratch root holding them, and the rules it ran with; the
//! findings each test expects are written here, line by line, from the files.

use xtask::finding::Exit;

use crate::fake::{Fake, run};
use crate::known::recorded;

/// The recorded case.
const CASE: &str = include_str!("../cases/typescript/house.txt");

/// The member's two test files, as the case holds them.
const DOCS: &str = "sdk/typescript/tests/docs.test.ts";
const SILENCED: &str = "sdk/typescript/tests/silenced.test.ts";

/// The member's manifest, by which the context finds it.
const MANIFEST: &str = "/r/sdk/typescript/package.json";

/// What a TypeScript test's doc that lacks each part says it holds.
const NO_SCENARIO: &str = "holds no paragraph that opens with `Scenario:`";

/// The opening of the line `verify` prints of a finding of `code` at `path` and `line`.
fn at(code: &str, path: &str, line: u32) -> String {
    format!("[{code}] {path}:{line}: ")
}

/// Returns the line `at` of `path` in the fake's files, counted from 1.
fn line_of(fake: &Fake, path: &str, at: usize) -> String {
    (fake.files.iter())
        .find(|(file, _)| file.ends_with(path))
        .and_then(|(_, text)| text.lines().nth(at - 1))
        .unwrap_or_default()
        .to_owned()
}

/// Returns the lines that `verify` printed of `code`.
fn printed(out: &[String], code: &str) -> Vec<String> {
    let head = format!("[{code}] ");
    out.iter()
        .filter(|line| line.starts_with(&head))
        .cloned()
        .collect()
}

/// A TypeScript test with no doc, or a doc missing a part, is a finding at its `test(`.
///
/// Scenario: the recorded case's `docs.test.ts` holds a test whose `/** … */`
/// is in the form, one with no comment above it, one whose doc has no
/// `Scenario:`, one under a line comment, and one whose doc is one line; and
/// `silenced.test.ts` one test whose doc is in the form.
///
/// Expected behavior:
/// - `verify --fast` gives one `TEST-005` each at lines 16, 26, 31 and 36 of
///   `docs.test.ts`, and none else;
/// - each line is the `test(` of the test that its finding names;
/// - the test under no comment and the one under a line comment have no doc;
///   the one with no `Scenario:` lacks that alone; the one-line doc lacks
///   both its `Scenario:` and its `Expected behavior:`;
/// - each fix says the form as a `/** … */` above the `test(`.
#[test]
fn a_typescript_test_with_no_doc_or_a_doc_missing_a_part_is_a_finding_at_its_test_call() {
    let (fake, args, _) = recorded(CASE);

    let run = run(&args, &fake);

    let found = printed(&run.out, "TEST-005");
    let expected: Vec<(u32, &str, &str)> = vec![
        (16, "a test with no doc", "has no doc"),
        (26, "a doc with no scenario", NO_SCENARIO),
        (31, "a test under a line comment", "has no doc"),
        (
            36,
            "a one-line doc",
            "holds no paragraph that opens with `Scenario:` and",
        ),
    ];
    assert_eq!(found.len(), expected.len(), "{found:#?}");
    for (line, (at_line, name, said)) in found.iter().zip(expected) {
        assert!(line.starts_with(&at("TEST-005", DOCS, at_line)), "{line}");
        assert!(line.contains(&format!("`{name}` {said}")), "{line}");
        assert!(
            line.contains("As a `/** … */` just above the `test(`"),
            "{line}"
        );
        let source = line_of(&fake, DOCS, at_line as usize);
        assert!(source.starts_with(&format!("test(\"{name}\"")), "{source}");
    }
    assert!(found[3].contains("`Expected behavior:`"), "{}", found[3]);
    assert_eq!(run.exit, Exit::Findings);
}

/// A TypeScript suppression with no rule or no reason, or one too wide, is `LINTS-002`.
///
/// Scenario: the recorded case's `silenced.test.ts` holds, in one test, an
/// `oxlint-disable-next-line` that names its rule and its reason, one that
/// names no reason, a file-wide `oxlint-disable`, an `eslint-disable-next-line`
/// with a reason, a bare `@ts-expect-error`, one with a reason, and a
/// comment `ast-grep-ignore`; in another, a bare `// @ts-ignore`, a bare
/// `/* @ts-expect-error */` and a `// @ts-ignore` with a reason; after it a
/// bare `// @ts-nocheck`; in a third, with no reason, a `/// @ts-ignore`, a
/// `/** @ts-ignore */`, a `// @ts-ignore:`, a `@ts-expect-error` on the last
/// line of a block, and a block whose `@ts-ignore` is not on its last line,
/// which TypeScript 7.0.2 does not read; and after it a bare `/// @ts-nocheck`.
///
/// Expected behavior:
/// - `verify --fast` gives one `LINTS-002` each at lines 15, 17, 18, 20, 24,
///   37, 39, 46, 57, 59, 61, 63 and 73 of `silenced.test.ts`, and none at the
///   three with their reasons nor at the block TypeScript does not read;
/// - each says what the TypeScript rule says, but the one at line 24, which
///   says what a comment that silences ast-grep says;
/// - the rules in the case are the tree's.
#[test]
fn a_typescript_suppression_with_no_rule_or_reason_or_too_wide_is_lints_002() {
    let (fake, args, _) = recorded(CASE);

    let run = run(&args, &fake);

    let found = printed(&run.out, "LINTS-002");
    let comments = [
        (15, "// oxlint-disable-next-line no-console"),
        (17, "/* oxlint-disable */"),
        (
            18,
            "// eslint-disable-next-line no-console -- the member runs no ESLint",
        ),
        (20, "// @ts-expect-error"),
        (24, "// ast-grep-ignore"),
        (37, "// @ts-ignore"),
        (39, "/* @ts-expect-error */"),
        (46, "// @ts-nocheck"),
        (57, "/// @ts-ignore"),
        (59, "/** @ts-ignore */"),
        (61, "// @ts-ignore:"),
        (63, "/**"),
        (73, "/// @ts-nocheck"),
    ];
    assert_eq!(found.len(), comments.len(), "{found:#?}");
    for (line, (at_line, comment)) in found.iter().zip(comments) {
        assert!(
            line.starts_with(&at("LINTS-002", SILENCED, at_line)),
            "{line}"
        );
        assert_eq!(line_of(&fake, SILENCED, at_line as usize).trim(), comment);
    }
    for line in found[..4].iter().chain(&found[5..]) {
        assert!(
            line.contains("names no rule or no reason in place"),
            "{line}"
        );
    }
    assert!(
        found[4].contains("The comment silences a structural rule with `ast-grep-ignore`"),
        "{}",
        found[4]
    );
    for (path, held) in [
        (
            "/r/tools/xtask/src/rules/ast-grep/rules/lints-002-typescript.yml",
            include_str!("../../../src/rules/ast-grep/rules/lints-002-typescript.yml"),
        ),
        (
            "/r/tools/xtask/src/rules/ast-grep/tests/lints-002-typescript-test.yml",
            include_str!("../../../src/rules/ast-grep/tests/lints-002-typescript-test.yml"),
        ),
        (
            "/r/tools/xtask/src/rules/docstring-typescript.yml",
            include_str!("../../../src/rules/docstring-typescript.yml"),
        ),
    ] {
        let recorded = (fake.files.iter())
            .find(|(file, _)| file.to_str() == Some(path))
            .map(|(_, text)| text.as_str());
        assert_eq!(recorded, Some(held), "{path}");
    }
}

/// The stage reads a member the change touches, alone, and none it does not.
///
/// Scenario: a tree with the member `sdk/typescript`; in git, one change
/// modifies a file of the member alone, and its control `docs/kit.md` alone.
///
/// Expected behavior:
/// - the first runs the stage's scan, its docs' scan and its comments' run
///   over `sdk/typescript` and over no crate;
/// - the control runs no command of ast-grep over the member, and the stage
///   does not run.
#[test]
fn the_stage_reads_a_member_the_change_touches_alone_and_none_it_does_not() {
    let touched = Fake::clean()
        .in_git(&format!("M\0{DOCS}\0"), "")
        .with_file(MANIFEST, "{}\n");
    let control = Fake::clean()
        .in_git("M\0docs/kit.md\0", "")
        .with_file(MANIFEST, "{}\n");

    run("verify --fast", &touched);
    run("verify --fast", &control);

    // The files a crate reads from outside its folder are read by rules given inline, to
    // learn what the change affects: no command of the stage.
    let walked: Vec<String> = (touched.lines("ast-grep").into_iter())
        .filter(|line| line.contains("--json=stream") && !line.contains("--inline-rules"))
        .collect();
    assert_eq!(walked.len(), 3, "{walked:#?}");
    assert!(
        walked
            .iter()
            .all(|line| line.ends_with("--json=stream sdk/typescript")),
        "{walked:#?}"
    );
    assert!(
        walked
            .iter()
            .any(|line| line.contains("--rule tools/xtask/src/rules/docstring-typescript.yml"))
    );
    assert!(
        walked
            .iter()
            .any(|line| line.contains("--lang typescript --kind comment"))
    );
    assert!(
        control
            .lines("sdk/typescript")
            .iter()
            .all(|line| !line.starts_with("ast-grep"))
    );
}
