// SPDX-License-Identifier: Apache-2.0
//! The registry of lints, `xtask::finding::lints`, held against the tree it
//! speaks for, read from the repository as it stands, as the test of the
//! tool's order reads its sources.
//!
//! That every id the tool can print is an entry is the compiler's: a finding
//! of the tool's own is made from a registered lint, and the structural rule
//! `code-foreign` refuses another tool's code written in the tool's sources.
//! What the compiler cannot see is held here: the structural rules are data,
//! so each rule's lint must be an entry; each entry's case must exist and
//! give its id, so that no entry names a lint that nothing prints; what
//! holds an entry must exist; and an id that one structural rule holds alone
//! takes that rule's note as its fix.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use xtask::finding::lints::{Entry, Fix, Lint};
use xtask::rules::structural::{lint_of, must_fail};
use xtask::system::{OsSystem, System};

/// The folder of the structural rules, from the repository's root.
const RULES: &str = "tools/xtask/src/rules/ast-grep/rules";

/// The tool's own folder, from the repository's root.
const HOME: &str = "tools/xtask/";

/// Returns the file that `path`, from the repository's root, names: a file of
/// the tool, under its folder, from the tool's folder, where its tests run,
/// with no climb, so that it stays the tool's own; or one of the root's files
/// the registry names, by a path written beside the tool's folder, so that
/// `verify` sees these tests read it; none for any other, which then cannot be
/// read.
fn file(path: &str) -> PathBuf {
    if let Some(own) = path.strip_prefix(HOME) {
        let plain = Path::new(own)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        return if plain {
            PathBuf::from(own)
        } else {
            PathBuf::new()
        };
    }
    let written = [
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cargo/config.toml"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../clippy.toml"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deny.toml"),
    ];
    written
        .into_iter()
        .find(|file| file.ends_with(path))
        .unwrap_or_default()
}

/// Returns the text of `path`, from the repository's root, or why not.
fn read(path: &str) -> Result<String, String> {
    OsSystem::default().read(&file(path))
}

/// Returns each structural rule's file name, its text and the lint its
/// findings carry: the one its `metadata` names, or its own id.
fn rules() -> Vec<(String, String, String)> {
    OsSystem::default()
        .list(&file(RULES))
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "yml"))
        .filter_map(|file| {
            let name = file.file_name()?.to_string_lossy().into_owned();
            let text = OsSystem::default().read(file).ok()?;
            let lint = lint_of(&text).map(|(_, lint)| lint).or_else(|| {
                text.lines()
                    .find_map(|line| line.strip_prefix("id: "))
                    .map(|id| id.trim().to_owned())
            })?;
            Some((name, text, lint))
        })
        .collect()
}

/// Returns the code an entry's findings print: its own id, or the code of
/// the tool it is shown as.
fn code(entry: &Entry) -> &'static str {
    entry.shown.unwrap_or(entry.id)
}

/// Whether `line` is a finding of `code`: `[code] path:line: what — fix: how`.
fn prints(line: &str, code: &str) -> bool {
    line.strip_prefix(&format!("[{code}] "))
        .and_then(|rest| rest.split_once(": "))
        .is_some_and(|(place, said)| {
            place
                .rsplit_once(':')
                .is_some_and(|(_, number)| number.parse::<u32>().is_ok())
                && said.contains(" — fix: ")
        })
}

/// Whether `text` names `code` as a finding names it: `[code] ` in a
/// string, or the whole string `"code"`.
fn names(text: &str, code: &str) -> bool {
    text.contains(&format!("[{code}] ")) || text.contains(&format!("\"{code}\""))
}

/// Returns the body of the item that opens at `start` in `text`: from its
/// first `{` to the brace that closes it.
fn body(text: &str, start: usize) -> &str {
    let rest = text.get(start..).unwrap_or_default();
    let Some(open) = rest.find('{') else {
        return rest;
    };
    let opened = rest.get(open..).unwrap_or_default();
    let mut depth = 0_usize;
    for (at, character) in opened.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return rest.get(..=open + at).unwrap_or(rest);
                }
            }
            _ => {}
        }
    }
    rest
}

/// Why the test that `case` names (`<file>::<test>`) does not give `code`,
/// or `None` when it does: the file holds `#[test] fn <test>`, and its body
/// names the code, or names a function or a constant of the file whose own
/// text does.
fn test_gives(case: &str, code: &str) -> Option<String> {
    let (file, test) = case
        .split_once(".rs::")
        .map(|(stem, name)| (format!("{stem}.rs"), name))?;
    let source = match read(&file) {
        Ok(source) => source,
        Err(why) => return Some(format!("`{file}` cannot be read: {why}")),
    };
    let head = format!("fn {test}(");
    let Some(start) = source.find(&head).filter(|at| {
        source
            .get(..*at)
            .is_some_and(|before| before.trim_end().ends_with("#[test]"))
    }) else {
        return Some(format!("`{file}` holds no `#[test] fn {test}`"));
    };
    let tested = body(&source, start);
    if names(tested, code) {
        return None;
    }
    let reached = tested
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .any(|word| {
            let function = source
                .find(&format!("fn {word}("))
                .is_some_and(|at| names(body(&source, at), code));
            // A constant runs to the `;` that ends its line.
            let constant = source.find(&format!("const {word}:")).is_some_and(|at| {
                let rest = source.get(at..).unwrap_or_default();
                names(rest.split(";\n").next().unwrap_or(rest), code)
            });
            function || constant
        });
    (!reached).then(|| {
        format!("the test `{test}` names no `[{code}]` and reaches nothing of its file that does")
    })
}

/// Why `entry`'s case does not give its code, or `None` when it does.
fn fault(entry: &Entry) -> Option<String> {
    let case = entry.case;
    let code = code(entry);
    if case.contains(".rs::") {
        return test_gives(case, code);
    }
    let text = match read(case) {
        Ok(text) => text,
        Err(why) => return Some(format!("`{case}` cannot be read: {why}")),
    };
    if let Some(stem) = case
        .rsplit('/')
        .next()
        .and_then(|name| name.strip_suffix("-test.yml"))
    {
        let rule = format!("{stem}.yml");
        let held = rules()
            .into_iter()
            .any(|(name, _, lint)| name == rule && lint == entry.id);
        return match (must_fail(&text), held) {
            (true, true) => None,
            (false, _) => Some(format!("`{case}` holds no case under `invalid:`")),
            (true, false) => Some(format!(
                "the rule `{rule}` gives no finding of `{}`",
                entry.id
            )),
        };
    }
    (!text.lines().any(|line| prints(line, code)))
        .then(|| format!("`{case}` prints no finding of `[{code}]`"))
}

/// Every structural rule gives its findings under a lint that an entry holds.
///
/// Scenario: every rule under `tools/xtask/src/rules/ast-grep/rules/` as the
/// tree holds it, each with the lint its `metadata` names or its own id.
///
/// Expected behavior:
/// - the tree holds at least one rule;
/// - no rule gives its findings under an id that no entry holds.
#[test]
fn every_structural_rule_gives_its_findings_under_a_lint_an_entry_holds() {
    let read = rules();
    let unheld: Vec<String> = read
        .iter()
        .filter(|(_, _, lint)| Lint::find(lint).is_none())
        .map(|(name, _, lint)| format!("`{RULES}/{name}` gives `{lint}`, which no entry holds"))
        .collect();

    assert_ne!(read, Vec::new());
    assert_eq!(unheld, Vec::<String>::new());
}

/// Every entry's case is in the tree and gives the entry's id.
///
/// Scenario: every entry of the registry, the house's and the stages', each
/// with its case as the tree holds it: a recorded run, a structural rule's
/// cases, or a test named by its file. What varies is the entry and the kind
/// of its case.
///
/// Expected behavior:
/// - a recorded run holds a finding line of the entry's id, or of the code
///   it is shown as;
/// - a rule's cases hold a case under `invalid:`, and the rule they are of
///   gives the entry's id;
/// - a named test is a `#[test]` of its file, and its body names the id, or
///   names a function or a constant of the file that does;
/// - no entry's case fails any of these.
#[test]
fn every_entry_s_case_is_in_the_tree_and_gives_its_id() {
    let faults: Vec<String> = Lint::every()
        .filter_map(|lint| fault(lint.entry()).map(|why| format!("{}: {why}", lint.id())))
        .collect();

    assert_eq!(faults, Vec::<String>::new());
}

/// What holds each entry is in the tree.
///
/// Scenario: every entry of the registry, each with the files it says hold
/// it.
///
/// Expected behavior:
/// - each file each entry names can be read by its written path: a file of
///   the tool, or a root file `file` writes, so that a file outside them is
///   missing here until it is written there.
#[test]
fn what_holds_each_entry_is_in_the_tree() {
    let missing: Vec<String> = Lint::every()
        .flat_map(|lint| {
            lint.entry()
                .held
                .iter()
                .filter(|path| read(path).is_err())
                .map(move |path| format!("{}: `{path}`", lint.id()))
        })
        .collect();

    assert_eq!(missing, Vec::<String>::new());
}

/// An id that one structural rule holds alone takes that rule's note as its fix.
///
/// Scenario: every structural rule of the tree, counted by the lint it gives;
/// and every entry whose fix is a rule's note.
///
/// Expected behavior:
/// - each lint that exactly one rule gives has, as its entry's fix, that
///   rule's whole text, whose `note` it reads;
/// - each entry whose fix is a rule's note is a lint that exactly one rule
///   gives.
#[test]
fn an_id_one_structural_rule_holds_alone_takes_that_rule_s_note_as_its_fix() {
    let mut by_lint: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, text, lint) in rules() {
        by_lint.entry(lint).or_default().push(text);
    }
    let alone: BTreeMap<&str, &str> = by_lint
        .iter()
        .filter_map(|(lint, texts)| match texts.as_slice() {
            [one] => Some((lint.as_str(), one.as_str())),
            _ => None,
        })
        .collect();
    let mut faults = Vec::new();
    for lint in Lint::every() {
        let entry = lint.entry();
        match (alone.get(entry.id), entry.fix) {
            (Some(rule), Fix::Note(text)) if *rule == text => {}
            (Some(_), _) => {
                faults.push(format!("{}: its fix is not its one rule's note", entry.id));
            }
            (None, Fix::Note(_)) => {
                faults.push(format!("{}: no one rule holds it alone", entry.id));
            }
            (None, Fix::Said(_)) => {}
        }
    }

    assert_eq!(faults, Vec::<String>::new());
}
