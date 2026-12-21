// SPDX-License-Identifier: Apache-2.0
//! The structural rules, which ast-grep runs from `ast-grep/` beside this
//! module: no inner `allow` (`LINTS-002`), no global slot (`PORT-001`), a
//! unit test names no input or output (`TEST-002`), every test asserts
//! something (`TEST-017`), the kernel reads a position by a `match` that
//! names every case of its sum (`SUM-001`), and the kernel's `shape` imports
//! no other folder of it, nor a section's folder a decider's (`MAP-009`).
//! ast-grep also reads, over the same
//! crates, each test's docstring, which [`docstring`] judges (`TEST-005`).
//!
//! The stage holds four things. Each rule has a file of cases with at least
//! one that must fail; `ast-grep test` passes every case; `ast-grep scan`
//! finds nothing in the crates that the change affects; and no comment there
//! silences a rule. A match is a finding under the rule's own id, with the
//! rule's `note` as its fix; a rule that names another lint in its
//! `metadata`, `lint: <ID>`, gives its findings under that lint, so that one
//! lint may be held by two rules, as ast-grep refuses two rules of one id.
//!
//! A comment that opens with `ast-grep-ignore` silences a rule for the code
//! it sits by, and names no reason that anything judges; a suppression names
//! its lint and its reason in place, or it is refused. So each such comment
//! is `LINTS-002`, whatever it names. A rule cannot find it, since the scan
//! obeys the comment, and one that names the rule's own id, or sits on a
//! file's first line, would silence the rule that looks for it. The comments
//! are therefore listed by `ast-grep run`, which obeys none.

use std::path::Path;

use serde_json::Value;

use crate::context::Context;
use crate::finding::lints::{House, Lint, Staged};
use crate::finding::{Code, Finding, Outcome, relative};
use crate::rules::{crate_folders, docstring, node_folders, parser, scan};
use crate::stage::tool::{Tool, at_file};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, PARSER_FOLDER, Parser, System};

mod silenced;

use silenced::silenced;
pub use silenced::suppressions;

/// The folder of the rules' configuration, under this crate's folder.
pub const FOLDER: &str = PARSER_FOLDER;

/// The id of a finding about the rules themselves: a rule with no case that
/// must fail, or a case that does not hold.
pub const LINT: Staged = parser::LINT;

/// The id of a comment that silences a structural rule: the rule that a
/// suppression names its lint and its reason in place, which `LINTS-002`'s
/// rule holds for an inner `allow`.
pub const SUPPRESSION: House = House::Lints002;

/// The kinds of the syntax tree that hold a comment, a doc comment among them.
const COMMENTS: &str = "line_comment, block_comment";

/// The rules that ast-grep adds of its own, about its suppression comments:
/// each comment they report is a finding of [`SUPPRESSION`] already.
const BUILT_IN: [&str; 2] = ["unused-suppression", "no-suppress-all"];

/// The structural rules.
#[derive(Clone, Copy, Debug)]
pub struct Structural;

impl Stage for Structural {
    fn name(&self) -> &'static str {
        LINT.id()
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        parser::decide(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = parser::tool(context);
        let folder = format!("{}/{FOLDER}", context.home);
        let mut outcome = Outcome::found(uncovered(system, &context.root, &folder));
        outcome.absorb(Outcome::found(parser::findings(context, system)));
        let test = Invocation::parser(
            Parser::Test,
            &context.home,
            &["--skip-snapshot-tests"],
            &context.root,
        );
        outcome.absorb(match tool.launch(system, &test) {
            Ok(output) => tool.judge(&test, &output, failed_cases(&output.stdout, &folder)),
            Err(failed) => failed,
        });
        let members = node_folders(context);
        if !members.is_empty() {
            outcome.absorb(scanned(&tool, system, context, &folder, &members));
            let typescript = &docstring::TYPESCRIPT;
            outcome.absorb(docstring::judged(
                &tool, system, context, typescript, &members,
            ));
            outcome.absorb(silenced(
                &tool,
                system,
                context,
                ("typescript", "comment"),
                &members,
            ));
        }
        let crates = crate_folders(context);
        if crates.is_empty() {
            if members.is_empty() {
                return outcome.noted(parser::ALONE.to_owned());
            }
            return outcome;
        }
        outcome.absorb(scanned(&tool, system, context, &folder, &crates));
        outcome.absorb(docstring::judged(
            &tool,
            system,
            context,
            &docstring::RUST,
            &crates,
        ));
        outcome.absorb(silenced(
            &tool,
            system,
            context,
            ("rust", COMMENTS),
            &crates,
        ));
        outcome
    }
}

/// Returns the findings of the rules of the configuration under `folder` over
/// `folders`, each under the lint its rule names.
fn scanned(
    tool: &Tool,
    system: &dyn System,
    context: &Context,
    folder: &str,
    folders: &[String],
) -> Outcome {
    scan(
        tool,
        system,
        context,
        &["--json=stream"],
        folders,
        |stdout| {
            let lints = lints(system, &context.root, folder);
            (matches(stdout, &context.root).into_iter())
                .map(|finding| named(finding, &lints))
                .collect()
        },
    )
}

/// Returns a finding for each rule under `folder` whose file of cases is
/// missing or holds no case that must fail. The cases of `rules/<name>.yml`
/// are `tests/<name>-test.yml`.
fn uncovered(system: &dyn System, root: &Path, folder: &str) -> Vec<Finding> {
    system
        .list(&root.join(folder).join("rules"))
        .iter()
        .filter_map(|rule| {
            let stem = rule.file_stem()?.to_string_lossy().into_owned();
            rule.extension().is_some_and(|ext| ext == "yml").then_some(stem)
        })
        .filter_map(|stem| {
            let cases = format!("{folder}/tests/{stem}-test.yml");
            let text = system.read(&root.join(&cases)).unwrap_or_default();
            (!must_fail(&text)).then(|| {
                at_file(
                    LINT,
                    &format!("{folder}/rules/{stem}.yml"),
                    &format!("The rule has no case that must fail in `{cases}`."),
                    &format!(
                        "Write `{cases}` with the rule's `id`, and at least one case under `invalid:` that the rule must match."
                    ),
                )
            })
        })
        .collect()
}

/// Returns the lint that each rule under `folder` names in its `metadata`,
/// as `(rule's id, lint)`.
fn lints(system: &dyn System, root: &Path, folder: &str) -> Vec<(String, String)> {
    system
        .list(&root.join(folder).join("rules"))
        .iter()
        .filter(|rule| rule.extension().is_some_and(|ext| ext == "yml"))
        .filter_map(|rule| system.read(rule).ok())
        .filter_map(|text| lint_of(&text))
        .collect()
}

/// Returns a rule's id and the lint its `metadata` names, `lint: <ID>`, where
/// it names one.
#[must_use]
pub fn lint_of(text: &str) -> Option<(String, String)> {
    let id = text
        .lines()
        .find_map(|line| line.strip_prefix("id: "))?
        .trim()
        .to_owned();
    let lint = text
        .lines()
        .skip_while(|line| line.trim_end() != "metadata:")
        .skip(1)
        .take_while(|line| line.starts_with(' '))
        .find_map(|line| line.trim().strip_prefix("lint: "))?
        .trim()
        .to_owned();
    Some((id, lint))
}

/// Returns `finding` under the lint that its rule names, where `lints` holds
/// one for the rule.
#[must_use]
pub fn named(mut finding: Finding, lints: &[(String, String)]) -> Finding {
    if let Some((_, lint)) = lints.iter().find(|(id, _)| *id == finding.lint.as_str()) {
        finding.lint = coded(lint);
    }
    finding
}

/// Returns the code of a rule's id or of the lint its `metadata` names: the
/// lint an entry holds, or the text as ast-grep gives it where none does,
/// which the tests of `tools/xtask/tests/lints/` hold never happens.
#[must_use]
pub fn coded(id: &str) -> Code {
    Lint::find(id).map_or_else(|| Code::foreign(id), Code::Lint)
}

/// Returns whether a file of cases holds a case under `invalid:`.
#[must_use]
pub fn must_fail(text: &str) -> bool {
    text.lines()
        .skip_while(|line| line.trim_end() != "invalid:")
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .any(|line| line.trim_start().starts_with("- "))
}

/// Returns a finding for each rule whose cases fail, from what
/// `ast-grep test` printed: a line `FAIL <id>  <marks>`, where `N` marks a
/// case that must pass and is matched, and `M` one that must fail and is not.
#[must_use]
pub fn failed_cases(stdout: &str, folder: &str) -> Vec<Finding> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            (words.next() == Some("FAIL")).then_some(())?;
            let id = words.next()?;
            let marks = words.next().unwrap_or_default();
            let noisy = marks.matches('N').count();
            let missing = marks.matches('M').count();
            let cases = format!("{folder}/tests/{}-test.yml", id.to_lowercase());
            Some(at_file(
                LINT,
                &cases,
                &format!(
                    "The cases of `{id}` do not hold: {noisy} case(s) that must pass are matched, and {missing} case(s) that must fail are not."
                ),
                &format!(
                    "Run `ast-grep test --config {folder}/sgconfig.yml --skip-snapshot-tests` to read which, and correct the rule or the case."
                ),
            ))
        })
        .collect()
}

/// Returns a finding for each match that `ast-grep scan --json=stream`
/// printed, one JSON object a line. What ast-grep's own rules say of its
/// suppression comments is left to [`suppressions`].
#[must_use]
pub fn matches(stdout: &str, root: &Path) -> Vec<Finding> {
    json_lines(stdout)
        .filter_map(|found| {
            let text = |key: &str| found.get(key).and_then(Value::as_str).map(str::to_owned);
            let rule = text("ruleId")?;
            (!BUILT_IN.contains(&rule.as_str())).then_some(())?;
            Some(Finding::new(
                coded(&rule),
                &relative(&text("file")?, root),
                start(&found),
                &text("message")?,
                &text("note").unwrap_or_else(|| {
                    "Read the rule's file under `tools/xtask/src/rules/ast-grep/rules`, and change the code as it says.".to_owned()
                }),
            ))
        })
        .collect()
}

/// Each line of a stream of JSON objects that reads as one; a line that is
/// not JSON is no match.
fn json_lines(stdout: &str) -> impl Iterator<Item = Value> + '_ {
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
}

/// The line a match starts at, counted from 1, as ast-grep counts from 0; a
/// file past four billion lines is past every allowance.
fn start(found: &Value) -> u32 {
    let line = found
        .get("range")
        .and_then(|range| range.get("start"))
        .and_then(|start| start.get("line"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    u32::try_from(line + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{coded, failed_cases, lint_of, matches, must_fail, named, suppressions};
    use crate::finding::Code;
    use crate::finding::lints::{House, Lint, Staged};
    use std::path::Path;

    /// A rule's lint that an entry holds is that lint, and any other text is ast-grep's code.
    ///
    /// Scenario: three texts a rule may give: `MAP-009`, a rule of the house;
    /// the id of the stage `ast-grep`; and `PLANTED-001`, which no entry
    /// holds.
    ///
    /// Expected behavior:
    /// - `MAP-009` is the house's lint `MAP-009`;
    /// - `ast-grep` is the stage's own lint;
    /// - `PLANTED-001` is another tool's code, as written.
    #[test]
    fn a_rule_s_lint_that_an_entry_holds_is_that_lint_and_any_other_text_is_a_foreign_code() {
        assert!(matches!(
            coded("MAP-009"),
            Code::Lint(Lint::House(House::Map009))
        ));
        assert!(matches!(
            coded(Staged::AstGrep.id()),
            Code::Lint(Lint::Staged(Staged::AstGrep))
        ));
        assert!(matches!(coded("PLANTED-001"), Code::Foreign(code) if code == "PLANTED-001"));
    }

    /// Two matches that ast-grep 0.51.3 printed for a planted copy, cut to the
    /// fields that are read.
    const SCAN: &str = r#"{"text":"pub static RAN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());","range":{"start":{"line":301,"column":0}},"file":"tools/xtask/src/finding.rs","ruleId":"PORT-001","severity":"error","note":"Pass the value in as a parameter, or as a field of the one value that holds the ports.","message":"A global slot holds state that a caller cannot pass in, so a test cannot see or reset it."}
{"text":"fn a_test_that_only_runs_the_code() {}","range":{"start":{"line":306,"column":4}},"file":"tools/xtask/src/finding.rs","ruleId":"TEST-017","severity":"error","note":"Assert the value that the code produces.","message":"The test asserts nothing, so it passes whatever the code does."}
Error: 2 error(s) found in code."#;

    /// Each match of ast-grep is a finding under its rule's id, with its note
    /// as the fix.
    ///
    /// Scenario: two matches that ast-grep printed for a planted copy, one of
    /// `PORT-001` on line 301 and one of `TEST-017` on line 306, counted from
    /// 0, each with its message and its note; and the line of errors that
    /// ast-grep prints after them.
    ///
    /// Expected behavior:
    /// - the findings are, in order, the whole `PORT-001` finding at line 302
    ///   and the whole `TEST-017` finding at line 307, each with its message as
    ///   what happened and its note as the fix, and no other.
    #[test]
    fn each_match_is_a_finding_under_its_rule_s_id_with_its_note_as_the_fix() {
        let found: Vec<String> = matches(SCAN, Path::new("/r"))
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            found,
            [
                "[PORT-001] tools/xtask/src/finding.rs:302: A global slot holds state that a caller cannot pass in, so a test cannot see or reset it. — fix: Pass the value in as a parameter, or as a field of the one value that holds the ports.",
                "[TEST-017] tools/xtask/src/finding.rs:307: The test asserts nothing, so it passes whatever the code does. — fix: Assert the value that the code produces.",
            ]
        );
    }

    /// Two rules that name one lint in their `metadata` give their findings
    /// under it, and a rule that names none keeps its own id.
    ///
    /// Scenario: the two rules of `MAP-009`, as their files under `rules/`
    /// open: `MAP-009`, and `MAP-009-sections`, ast-grep's own id for the
    /// second, each naming `lint: MAP-009`; and `PORT-001`, which names no
    /// lint. One match of each, as ast-grep prints its rule's id.
    ///
    /// Expected behavior:
    /// - the rules name, in order, `MAP-009` and `MAP-009` as their lint, and
    ///   `PORT-001` names none;
    /// - the findings of the first two are `MAP-009` findings, and the third
    ///   stays `PORT-001`.
    #[test]
    fn two_rules_that_name_one_lint_give_their_findings_under_it() {
        let rules = [
            "id: MAP-009\nlanguage: Rust\nmetadata:\n  lint: MAP-009\n",
            "id: MAP-009-sections\nlanguage: Rust\nrule:\n  kind: use_declaration\nmetadata:\n  lint: MAP-009\n",
            "id: PORT-001\nlanguage: Rust\n",
        ];
        let lints: Vec<(String, String)> = rules.iter().filter_map(|text| lint_of(text)).collect();
        let finding = |rule: &str| {
            named(
                crate::finding::Finding::new(
                    super::coded(rule),
                    "a.rs",
                    1,
                    "it matched",
                    "mend it",
                ),
                &lints,
            )
            .lint
            .to_string()
        };

        assert_eq!(
            lints,
            [
                ("MAP-009".to_owned(), "MAP-009".to_owned()),
                ("MAP-009-sections".to_owned(), "MAP-009".to_owned()),
            ]
        );
        assert_eq!(
            [
                finding("MAP-009"),
                finding("MAP-009-sections"),
                finding("PORT-001")
            ],
            ["MAP-009", "MAP-009", "PORT-001"]
        );
    }

    /// Four comments that `ast-grep run --kind` printed for the planted module
    /// of `tests/verify/cases/suppressed.txt`, cut to the fields that are
    /// read: two suppressions, a doc comment and one whose prose names the word.
    const RUN: &str = r#"{"text":"// ast-grep-ignore: PORT-001","range":{"start":{"line":0,"column":0}},"file":"crates/planted/src/suppressed.rs"}
{"text":"//! A planted module, not compiled: each comment that ast-grep reads as a\n","range":{"start":{"line":2,"column":0}},"file":"crates/planted/src/suppressed.rs"}
{"text":"/// ast-grep-ignore: TEST-017 the reason, which no stage judges\n","range":{"start":{"line":27,"column":4}},"file":"crates/planted/src/suppressed.rs"}
{"text":"// A comment that names ast-grep-ignore in its prose silences nothing.","range":{"start":{"line":31,"column":4}},"file":"crates/planted/src/suppressed.rs"}"#;

    /// A comment that opens with `ast-grep-ignore` is a `LINTS-002` finding,
    /// and one whose prose names the word is not.
    ///
    /// Scenario: four comments that ast-grep printed of a planted module: a
    /// line comment that opens with `ast-grep-ignore`, on line 0; a module's
    /// doc comment; a doc comment that opens with `ast-grep-ignore` and gives a
    /// reason, on line 27; and a line comment whose prose names that word.
    ///
    /// Expected behavior:
    /// - the findings are two `LINTS-002` findings, at lines 1 and 28, and no
    ///   other, each asserted whole: the comment silences a structural rule
    ///   whose reason no stage judges where it sits; the fix is to remove the
    ///   comment, and fix the finding it silences or record it in `known.toml`
    ///   with its reason.
    #[test]
    fn a_comment_that_opens_with_ast_grep_ignore_is_lints_002_and_prose_is_not() {
        let found: Vec<String> = suppressions(RUN, Path::new("/r"))
            .iter()
            .map(ToString::to_string)
            .collect();

        let what = "The comment silences a structural rule with `ast-grep-ignore`, and no stage judges its reason where it sits. — fix: Remove the comment, and fix the finding it silences, or record the finding in `known.toml` with its reason.";
        assert_eq!(
            found,
            [
                format!("[LINTS-002] crates/planted/src/suppressed.rs:1: {what}"),
                format!("[LINTS-002] crates/planted/src/suppressed.rs:28: {what}"),
            ]
        );
    }

    /// What ast-grep says of its own suppression comments is no finding of the
    /// scan.
    ///
    /// Scenario: what ast-grep printed of a doc comment that silences nothing,
    /// under its rule `unused-suppression`, and of a comment that names no
    /// rule, under its rule `no-suppress-all`.
    ///
    /// Expected behavior:
    /// - neither is a finding.
    #[test]
    fn what_ast_grep_says_of_its_own_comments_is_no_finding_of_the_scan() {
        // What ast-grep 0.51.3 printed of a doc comment that silences nothing,
        // and, under `--error=no-suppress-all`, of one that names no rule,
        // cut to the fields that are read.
        let scan = r#"{"text":" ast-grep-ignore: TEST-017 the reason, which no stage judges\n","range":{"start":{"line":27,"column":7}},"file":"crates/planted/src/suppressed.rs","ruleId":"unused-suppression","severity":"hint","note":null,"message":"Unused 'ast-grep-ignore' directive."}
{"text":"// ast-grep-ignore","range":{"start":{"line":20,"column":4}},"file":"src/lib.rs","ruleId":"no-suppress-all","severity":"error","note":"Use 'ast-grep-ignore: rule-id' to suppress specific rules.","message":"ast-grep-ignore must specify rule IDs."}"#;

        assert_eq!(matches(scan, Path::new("/r")), []);
    }

    /// What ast-grep 0.51.3 printed for one rule whose cases fail both ways.
    const TEST: &str = "Running 2 tests\n\n----------- Case Details -----------\n[Noisy] Expect PORT-001 to report no issue, but some issues found in:\n\n  static COUNT: AtomicUsize = AtomicUsize::new(0);\n\nFAIL PORT-001  NM\nPASS TEST-017  .........\n";

    /// A structural rule whose cases fail is one finding, at its file of cases.
    ///
    /// Scenario: what `ast-grep test` printed for two rules of the folder
    /// `x/rules`: `PORT-001`, which fails with one case that must pass and is
    /// matched and one that must fail and is not, and `TEST-017`, which passes.
    ///
    /// Expected behavior:
    /// - the one finding is the whole
    ///   ``[ast-grep] x/rules/tests/port-001-test.yml:1: The cases of `PORT-001` do not hold: 1 case(s) that must pass are matched, and 1 case(s) that must fail are not. — fix: Run `ast-grep test --config x/rules/sgconfig.yml --skip-snapshot-tests` to read which, and correct the rule or the case.``.
    #[test]
    fn a_rule_whose_cases_fail_is_one_finding_at_its_file_of_cases() {
        let found: Vec<String> = failed_cases(TEST, "x/rules")
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            found,
            [
                "[ast-grep] x/rules/tests/port-001-test.yml:1: The cases of `PORT-001` do not hold: 1 case(s) that must pass are matched, and 1 case(s) that must fail are not. — fix: Run `ast-grep test --config x/rules/sgconfig.yml --skip-snapshot-tests` to read which, and correct the rule or the case."
            ]
        );
    }

    /// A file of cases must hold a case under `invalid:`.
    ///
    /// Scenario: four files of cases: one with a case under `valid:` and one
    /// under `invalid:`; one whose `invalid:` holds nothing; one whose
    /// `invalid:` is an empty list; and an empty file.
    ///
    /// Expected behavior:
    /// - the first holds a case that must fail;
    /// - none of the other three does.
    #[test]
    fn a_file_of_cases_must_hold_a_case_under_invalid() {
        assert!(must_fail(
            "id: A\nvalid:\n  - |\n    x\ninvalid:\n  - |\n    y\n"
        ));
        assert!(!must_fail("id: A\nvalid:\n  - |\n    x\ninvalid:\n"));
        assert!(!must_fail("id: A\ninvalid: []\nvalid:\n  - |\n    x\n"));
        assert!(!must_fail(""));
    }
}
