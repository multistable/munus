// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask explain`: what the registry of lints, [`crate::finding::lints`],
//! says of one id, in the finding's one form; with no id, every id.
//!
//! The answer is a finding of the lint: its path is the first file that holds
//! the lint, its words are the rule, its reason and its case that must fail,
//! and its fix is the entry's general fix. A lint whose findings another
//! tool prints says the code they carry, and that code is answered with the
//! lint's entry: Clippy's lint that holds `OUT-001` answers as `OUT-001`.
//!
//! An id that no entry holds is refused, naming the ids nearest it: those at
//! the least number of edits of one character, letters' case aside, every
//! tie among them in the registry's order; and none where even those are
//! more than half the id's length away. Another tool's own code has no
//! entry, and the refusal says that it is that tool's to explain; a code of a
//! tool that a stage runs, the Rust compiler's `E0425`, a lint of Clippy's,
//! TypeScript's `TS2322` or a rule of oxlint's such as `eslint(no-debugger)`,
//! is refused naming whose code it is and what explains it; and where it is
//! near a code that an entry shows, by the same measure, naming that entry
//! first. A code of oxlint's form is not said to be a rule: the stage prints
//! codes of that form that are not, such as `typescript(tsconfig-error)`.

use super::joined;
use crate::finding::lints::Lint;
use crate::finding::{Finding, ToolFailure};

/// Returns the lines of `cargo xtask explain` with no id: one for each lint,
/// in the registry's order, each a command that runs as written, with the
/// lint's rule.
#[must_use]
pub fn list() -> Vec<String> {
    Lint::every()
        .map(|lint| format!("cargo xtask explain {}  # {}", lint.id(), lint.entry().rule))
        .collect()
}

/// Returns the answer for `id`: the entry that holds it, or whose findings
/// another tool prints under it, as a finding of its lint.
///
/// # Errors
///
/// Returns a [`ToolFailure`] of `xtask` that names the ids nearest `id`, when
/// no entry holds it.
pub fn answer(id: &str) -> Result<Finding, ToolFailure> {
    Lint::find(id)
        .or_else(|| Lint::every().find(|lint| lint.entry().shown == Some(id)))
        .map(said)
        .ok_or_else(|| missed(id))
}

/// Returns the entry of `lint` as a finding of it.
fn said(lint: Lint) -> Finding {
    let entry = lint.entry();
    let shown = entry.shown.map_or_else(String::new, |code| {
        format!(
            " The rule of the house is shown under `{code}`, the code of the other tool's lint that holds it."
        )
    });
    Finding::new(
        lint,
        entry.held.first().copied().unwrap_or_default(),
        1,
        &format!(
            "{}, {}.{shown} Its case that must fail: `{}`.",
            entry.rule.trim_end_matches('.'),
            entry.reason,
            entry.case
        ),
        entry.fix.text(),
    )
}

/// Returns the refusal of an id that no entry holds: whose code it is and what
/// explains it, where it is another tool's, naming first the entry whose
/// shown code is nearest it, where one is near; else naming the nearest ids.
fn missed(id: &str) -> ToolFailure {
    let missed = format!("`{id}` names no lint of `cargo xtask explain`");
    if let Some((whose, explains)) = foreign(id) {
        let Some((lint, code)) = nearest_shown(id) else {
            return ToolFailure::new(
                "xtask",
                &format!("{missed}: it is {whose}."),
                &format!("{explains}; `cargo xtask explain` alone lists every id of the house"),
            );
        };
        return ToolFailure::new(
            "xtask",
            &format!(
                "{missed}; `{}` is nearest, the house's rule shown under `{code}`. Else it is {whose}.",
                lint.id()
            ),
            &format!("Run `cargo xtask explain {}`. Else: {explains}", lint.id()),
        );
    }
    let near = nearest(id);
    let quoted: Vec<String> = near.iter().map(|near| format!("`{near}`")).collect();
    let message = match quoted.as_slice() {
        [] => format!("{missed}, and no id is near it."),
        [one] => format!("{missed}; {one} is nearest."),
        several => format!("{missed}; {} are nearest.", joined(several, "and")),
    };
    let elsewhere = "another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain";
    let fix = if near.is_empty() {
        format!("Run `cargo xtask explain` to list every id; {elsewhere}")
    } else {
        let runs: Vec<String> = near
            .iter()
            .map(|near| format!("`cargo xtask explain {near}`"))
            .collect();
        format!(
            "Run {}; `cargo xtask explain` alone lists every id, and {elsewhere}",
            joined(&runs, "or")
        )
    };
    ToolFailure::new("xtask", &message, &fix)
}

/// Whose code `id` is, where it is the code of a tool that a stage runs and
/// reports under the tool's own code, and what explains it: the Rust
/// compiler's `E` and four digits; Clippy's `clippy::` and a lint's name;
/// TypeScript's compiler's `TS` and digits; and oxlint's `<plugin>(<rule>)`.
fn foreign(id: &str) -> Option<(String, String)> {
    let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let word = |text: &str| {
        !text.is_empty()
            && (text.chars())
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-/".contains(c))
    };
    if id
        .strip_prefix('E')
        .is_some_and(|number| number.len() == 4 && digits(number))
    {
        return Some((
            "a code of the Rust compiler, under which a stage of `verify` reports the compiler's error".to_owned(),
            format!("Run `rustc --explain {id}`, which explains it"),
        ));
    }
    if let Some(name) = id.strip_prefix("clippy::").filter(|name| word(name)) {
        return Some((
            "a lint of Clippy's, under which a stage of `verify` reports what the lint finds"
                .to_owned(),
            format!(
                "Clippy's page for the lint explains it: `https://rust-lang.github.io/rust-clippy/master/index.html#{name}`"
            ),
        ));
    }
    if id.strip_prefix("TS").is_some_and(digits) {
        return Some((
            "a code of TypeScript's compiler, under which the stage of a TypeScript member reports the compiler's error".to_owned(),
            "The finding quotes the compiler's message, which explains it; `node_modules/.bin/tsc --project tsconfig.json --noEmit --pretty false` in the member's folder prints it whole".to_owned(),
        ));
    }
    let (plugin, rule) = id.strip_suffix(')')?.split_once('(')?;
    (word(plugin) && word(rule)).then(|| {
        (
            format!("a code of oxlint's form, `{rule}` under `{plugin}`, under which the stage of a TypeScript member reports what the linter says"),
            format!("The finding quotes oxlint's message; where the code is a rule, oxlint's page for it explains it, `https://oxc.rs/docs/guide/usage/linter/rules/{plugin}/{rule}.html`, and `node_modules/.bin/oxlint --rules` in the member's folder lists every rule"),
        )
    })
}

/// Returns the lint whose shown code, another tool's, is nearest `id`, letters'
/// case aside, with that code: the first in the registry's order at the least
/// distance; none when no lint shows a code, or that distance is more than
/// half the length of `id`, as for [`nearest`].
fn nearest_shown(id: &str) -> Option<(Lint, &'static str)> {
    let asked = id.to_lowercase();
    let shown = Lint::every().filter_map(|lint| Some((lint, lint.entry().shown?)));
    let (score, lint, code) = shown
        .map(|(lint, code)| (distance(&asked, &code.to_lowercase()), lint, code))
        .min_by_key(|(score, _, _)| *score)?;
    (score * 2 <= id.chars().count()).then_some((lint, code))
}

/// Returns the ids at the least distance from `id`, letters' case aside,
/// every tie, in the registry's order; none when that distance is more than
/// half the length of `id`.
fn nearest(id: &str) -> Vec<&'static str> {
    let asked = id.to_lowercase();
    let scored: Vec<(usize, &'static str)> = Lint::every()
        .map(|lint| (distance(&asked, &lint.id().to_lowercase()), lint.id()))
        .collect();
    let Some(least) = scored.iter().map(|(score, _)| *score).min() else {
        return Vec::new();
    };
    if least * 2 > id.chars().count() {
        return Vec::new();
    }
    scored
        .into_iter()
        .filter(|(score, _)| *score == least)
        .map(|(_, near)| near)
        .collect()
}

/// Returns the number of edits of one character, each an insertion, a
/// removal or a substitution, that turn `from` into `to`.
fn distance(from: &str, to: &str) -> usize {
    let target: Vec<char> = to.chars().collect();
    // One row of the table at a time: `row[j]` is the distance from the part
    // of `from` read so far to the first `j` characters of `to`.
    let mut row: Vec<usize> = (0..=target.len()).collect();
    for (at, source) in from.chars().enumerate() {
        let mut diagonal = at;
        if let Some(first) = row.first_mut() {
            *first = at + 1;
        }
        for (column, wanted) in target.iter().enumerate() {
            let above = row.get(column + 1).copied().unwrap_or_default();
            let left = row.get(column).copied().unwrap_or_default();
            let substituted = diagonal + usize::from(source != *wanted);
            diagonal = above;
            if let Some(cell) = row.get_mut(column + 1) {
                *cell = substituted.min(above + 1).min(left + 1);
            }
        }
    }
    row.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{answer, distance, list, nearest};
    use crate::finding::lints::{House, Lint, Staged};

    /// The distance between two texts is the least number of edits of one character.
    ///
    /// Scenario: pairs of texts that differ by nothing, by one substitution,
    /// one insertion or one removal, by two characters swapped, and by every
    /// character; the empty text against a word.
    ///
    /// Expected behavior:
    /// - `gen` from `gen` is 0;
    /// - `MAP-001` from `MAP-002` is 1, a substitution;
    /// - `MAP-01` from `MAP-011` is 1, an insertion, and the other way 1, a
    ///   removal;
    /// - `gne` from `gen` is 2, two substitutions;
    /// - `abc` from `xyz` is 3;
    /// - the empty text from `deny` is 4, and `deny` from the empty text is 4.
    #[test]
    fn the_distance_between_two_texts_is_the_least_number_of_edits() {
        assert_eq!(distance("gen", "gen"), 0);
        assert_eq!(distance("MAP-001", "MAP-002"), 1);
        assert_eq!(distance("MAP-01", "MAP-011"), 1);
        assert_eq!(distance("MAP-011", "MAP-01"), 1);
        assert_eq!(distance("gne", "gen"), 2);
        assert_eq!(distance("abc", "xyz"), 3);
        assert_eq!(distance("", "deny"), 4);
        assert_eq!(distance("deny", ""), 4);
    }

    /// The nearest ids are every id at the least distance, letters' case aside, or none when that is far.
    ///
    /// Scenario: ids that no entry holds, asked of the registry as it
    /// stands: `MAP-01`, one insertion from three ids; `TEST-17`, one from
    /// `TEST-017` alone; `pin-001`, which differs from `PIN-001` only in its
    /// letters' case; `nextes`, one from the stage `nextest`; at the bound,
    /// `gexx`, of four letters, two edits from `gen` and no nearer to any
    /// id, and `gxxx`, three from it; and `frobnicate` and the empty text,
    /// near nothing. What varies is the id.
    ///
    /// Expected behavior:
    /// - `MAP-01` names `MAP-001`, `MAP-011` and `MAP-012`, in the registry's
    ///   order;
    /// - `TEST-17` names `TEST-017` alone;
    /// - `pin-001` names `PIN-001` alone;
    /// - `nextes` names `nextest` alone;
    /// - `gexx`, exactly half its length away, names `gen`;
    /// - `gxxx`, one edit further, names none;
    /// - `frobnicate` and the empty text name none.
    #[test]
    fn the_nearest_ids_are_every_tie_at_the_least_distance_or_none_when_far() {
        assert_eq!(nearest("MAP-01"), ["MAP-001", "MAP-011", "MAP-012"]);
        assert_eq!(nearest("TEST-17"), ["TEST-017"]);
        assert_eq!(nearest("pin-001"), ["PIN-001"]);
        assert_eq!(nearest("nextes"), ["nextest"]);
        assert_eq!(nearest("gexx"), ["gen"]);
        assert_eq!(nearest("gxxx"), Vec::<&str>::new());
        assert_eq!(nearest("frobnicate"), Vec::<&str>::new());
        assert_eq!(nearest(""), Vec::<&str>::new());
    }

    /// Every lint of the registry is one line of the list, in its order, and each line answers.
    ///
    /// Scenario: the list of `cargo xtask explain` with no id, beside the
    /// registry as it stands, the house's lints first and the stages' after.
    ///
    /// Expected behavior:
    /// - the list holds one line for each lint, in the registry's order, each
    ///   `cargo xtask explain <id>  # <rule>`;
    /// - the id each line names is answered with that lint's entry.
    #[test]
    fn every_lint_is_one_line_of_the_list_in_its_order_and_each_answers() {
        let lines = list();

        let every: Vec<String> = Lint::every()
            .map(|lint| format!("cargo xtask explain {}  # {}", lint.id(), lint.entry().rule))
            .collect();
        assert_eq!(lines, every);
        for (line, lint) in lines.iter().zip(Lint::every()) {
            let id = line
                .strip_prefix("cargo xtask explain ")
                .and_then(|rest| rest.split_once("  # "))
                .map(|(id, _)| id);
            assert_eq!(
                id.map(|id| answer(id).map(|said| said.lint.to_string())),
                Some(Ok(lint.id().to_owned())),
                "{line}"
            );
        }
    }

    /// A code that another tool prints for a rule of the house is answered with that rule's entry.
    ///
    /// Scenario: Clippy's `clippy::disallowed_methods`, the code that the
    /// findings of `OUT-001` carry, and `clippy::fn_params_excessive_bools`,
    /// that of `NAME-005`; `OUT-001` asked by its own id; and Clippy's code
    /// written in other letters' case, `Clippy::Disallowed_Methods`.
    ///
    /// Expected behavior:
    /// - the first is answered as a finding of `OUT-001`, and the second of
    ///   `NAME-005`;
    /// - each answer says that the rule of the house is shown under the
    ///   code asked;
    /// - `OUT-001` asked by its id gives the same answer as its code;
    /// - the code in other letters' case is refused, as any code no entry
    ///   holds: it names no lint of `cargo xtask explain`.
    #[test]
    fn a_code_another_tool_prints_for_a_rule_is_answered_with_its_entry() {
        let out = answer("clippy::disallowed_methods").map(|said| said.to_string());
        let name = answer("clippy::fn_params_excessive_bools").map(|said| said.to_string());

        let shown = |code: &str| {
            format!(
                "The rule of the house is shown under `{code}`, the code of the other tool's lint that holds it."
            )
        };
        assert!(
            out.as_ref()
                .is_ok_and(|line| line.starts_with("[OUT-001] clippy.toml:1: ")
                    && line.contains(&shown("clippy::disallowed_methods"))),
            "{out:?}"
        );
        assert!(
            name.as_ref()
                .is_ok_and(|line| line.starts_with("[NAME-005] clippy.toml:1: ")
                    && line.contains(&shown("clippy::fn_params_excessive_bools"))),
            "{name:?}"
        );
        assert_eq!(answer("OUT-001").map(|said| said.to_string()), out);
        assert!(answer("Clippy::Disallowed_Methods").is_err_and(|refused| {
            refused
                .message
                .starts_with("`Clippy::Disallowed_Methods` names no lint of `cargo xtask explain`")
        }),);
    }

    /// The answer is the entry, whole, in the finding's form.
    ///
    /// Scenario: the stage `gen`'s own id, whose entry the registry holds,
    /// and the house's `GUIDE-001`.
    ///
    /// Expected behavior:
    /// - `gen` is answered with
    ///   ``[gen] tools/xtask/src/gen/report.rs:1: Every generated file is what its generator writes from the tree, so that one command mends a stale one. Its case that must fail: `tools/xtask/tests/verify/cases/gen/check-stale.txt`. — fix: Run `cargo xtask gen`, and keep what it writes in the change.``;
    /// - `GUIDE-001` is answered at `tools/xtask/src/stages/guides/claims.rs:1`,
    ///   with its rule, its reason, its case and its fix as its entry holds
    ///   them.
    #[test]
    fn the_answer_is_the_entry_whole_in_the_finding_s_form() {
        let entry = Lint::from(House::Guide001).entry();

        let guide = answer("GUIDE-001").map(|said| said.to_string());

        assert_eq!(
            answer(Staged::Gen.id()).map(|said| said.to_string()),
            Ok("[gen] tools/xtask/src/gen/report.rs:1: Every generated file is what its generator writes from the tree, so that one command mends a stale one. Its case that must fail: `tools/xtask/tests/verify/cases/gen/check-stale.txt`. — fix: Run `cargo xtask gen`, and keep what it writes in the change.".to_owned())
        );
        assert_eq!(
            guide,
            Ok(format!(
                "[GUIDE-001] tools/xtask/src/stages/guides/claims.rs:1: {}, {}. Its case that must fail: `{}`. — fix: {}",
                entry.rule.trim_end_matches('.'),
                entry.reason,
                entry.case,
                entry.fix.text()
            ))
        );
    }

    /// An id that no entry holds is refused with the nearest, every tie named, or with none.
    ///
    /// Scenario: `MAP-01`, which three ids tie nearest; `TEST-17`, which one
    /// id is nearest; `pin-001`, which differs from `PIN-001` only in its
    /// letters' case; and `frobnicate`, near no id.
    ///
    /// Expected behavior:
    /// - `MAP-01` is refused by `xtask` with
    ///   ``tool `xtask` failed: `MAP-01` names no lint of `cargo xtask explain`; `MAP-001`, `MAP-011` and `MAP-012` are nearest. — fix: Run `cargo xtask explain MAP-001`, `cargo xtask explain MAP-011` or `cargo xtask explain MAP-012`; `cargo xtask explain` alone lists every id, and another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.``;
    /// - `TEST-17` is refused naming `TEST-017` alone, with the fix to run
    ///   `cargo xtask explain TEST-017`;
    /// - `pin-001` is refused, not answered, naming `PIN-001` alone;
    /// - `frobnicate` is refused with
    ///   ``tool `xtask` failed: `frobnicate` names no lint of `cargo xtask explain`, and no id is near it. — fix: Run `cargo xtask explain` to list every id; another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.``.
    #[test]
    fn an_id_no_entry_holds_is_refused_with_the_nearest_every_tie_or_none() {
        let refused = |id: &str| answer(id).map_err(|refused| refused.to_string());

        assert_eq!(
            refused("MAP-01"),
            Err("tool `xtask` failed: `MAP-01` names no lint of `cargo xtask explain`; `MAP-001`, `MAP-011` and `MAP-012` are nearest. — fix: Run `cargo xtask explain MAP-001`, `cargo xtask explain MAP-011` or `cargo xtask explain MAP-012`; `cargo xtask explain` alone lists every id, and another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.".to_owned())
        );
        assert_eq!(
            refused("TEST-17"),
            Err("tool `xtask` failed: `TEST-17` names no lint of `cargo xtask explain`; `TEST-017` is nearest. — fix: Run `cargo xtask explain TEST-017`; `cargo xtask explain` alone lists every id, and another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.".to_owned())
        );
        assert_eq!(
            refused("pin-001"),
            Err("tool `xtask` failed: `pin-001` names no lint of `cargo xtask explain`; `PIN-001` is nearest. — fix: Run `cargo xtask explain PIN-001`; `cargo xtask explain` alone lists every id, and another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.".to_owned())
        );
        assert_eq!(
            refused("frobnicate"),
            Err("tool `xtask` failed: `frobnicate` names no lint of `cargo xtask explain`, and no id is near it. — fix: Run `cargo xtask explain` to list every id; another tool's own code, such as the Rust compiler's `E0425`, a lint of Clippy's, TypeScript's `TS2322` or oxlint's `eslint(no-debugger)`, is that tool's to explain.".to_owned())
        );
    }

    /// A code of another tool's that is near a code an entry shows names that entry first.
    ///
    /// Scenario: `clippy::disallowed_method`, one letter from `clippy::disallowed_methods`,
    /// which `OUT-001` shows; `clippy::fn_params_excessive_bool`, one letter from the code another
    /// entry shows; and `clippy::map_identity`, far from both.
    ///
    /// Expected behavior:
    /// - the first is refused naming `OUT-001` as nearest, then as a lint of Clippy's, its fix
    ///   `cargo xtask explain OUT-001` first, then the lint's page;
    /// - the second names the entry that shows `clippy::fn_params_excessive_bools` first;
    /// - the third names no entry: it is a lint of Clippy's alone.
    #[test]
    fn a_near_miss_of_a_code_an_entry_shows_names_that_entry_first() {
        let refused = |id: &str| answer(id).map_err(|refused| refused.to_string());
        let shows = |code: &str| {
            Lint::every()
                .find(|lint| lint.entry().shown == Some(code))
                .map(Lint::id)
                .unwrap_or_default()
        };

        let method = refused("clippy::disallowed_method");
        let bools = refused("clippy::fn_params_excessive_bool");
        let far = refused("clippy::map_identity");

        assert!(
            method.as_ref().is_err_and(|line| line.contains(
                "; `OUT-001` is nearest, the house's rule shown under `clippy::disallowed_methods`. Else it is a lint of Clippy's,"
            ) && line.contains("— fix: Run `cargo xtask explain OUT-001`. Else: Clippy's page")),
            "{method:?}"
        );
        let entry = shows("clippy::fn_params_excessive_bools");
        assert!(
            bools
                .as_ref()
                .is_err_and(|line| line.contains(&format!("; `{entry}` is nearest,"))),
            "{bools:?}"
        );
        assert!(
            far.as_ref()
                .is_err_and(|line| !line.contains("is nearest")
                    && line.contains(": it is a lint of Clippy's,")),
            "{far:?}"
        );
    }

    /// A code of a tool that a stage runs is refused naming whose code it is and what explains it.
    ///
    /// Scenario: the Rust compiler's `E0425`; Clippy's `clippy::map_identity`, which no entry
    /// shows; TypeScript's `TS2322`; oxlint's `eslint(no-debugger)` and
    /// `typescript(no-floating-promises)`, rules, and `typescript(tsconfig-error)`, which the
    /// stage prints for a configuration oxlint cannot read and is no rule; and `TS23x`, which is
    /// none of them.
    ///
    /// Expected behavior:
    /// - `E0425` is refused as a code of the Rust compiler, its fix `rustc --explain E0425`;
    /// - `clippy::map_identity` is refused as a lint of Clippy's, its fix the lint's page;
    /// - `TS2322` is refused with
    ///   ``tool `xtask` failed: `TS2322` names no lint of `cargo xtask explain`: it is a code of TypeScript's compiler, under which the stage of a TypeScript member reports the compiler's error. — fix: The finding quotes the compiler's message, which explains it; `node_modules/.bin/tsc --project tsconfig.json --noEmit --pretty false` in the member's folder prints it whole; `cargo xtask explain` alone lists every id of the house.``;
    /// - each code of oxlint's form is refused as a code of that form, under its plugin, never
    ///   said to be a rule: its fix sends to the page of a rule only where the code is one;
    /// - `TS23x` is refused as any id no entry holds, naming no tool.
    #[test]
    fn a_code_of_a_tool_a_stage_runs_is_refused_naming_whose_it_is_and_what_explains_it() {
        let refused = |id: &str| answer(id).map_err(|refused| refused.to_string());

        let rust = refused("E0425");
        let clippy = refused("clippy::map_identity");
        let debugger = refused("eslint(no-debugger)");
        let promise = refused("typescript(no-floating-promises)");
        let configuration = refused("typescript(tsconfig-error)");
        let other = refused("TS23x");

        assert!(
            rust.as_ref()
                .is_err_and(|line| line.contains(": it is a code of the Rust compiler,")
                    && line.contains("fix: Run `rustc --explain E0425`, which explains it;")),
            "{rust:?}"
        );
        assert!(
            clippy
                .as_ref()
                .is_err_and(|line| line.contains(": it is a lint of Clippy's,")
                    && line.contains(
                        "`https://rust-lang.github.io/rust-clippy/master/index.html#map_identity`"
                    )),
            "{clippy:?}"
        );
        assert_eq!(
            refused("TS2322"),
            Err("tool `xtask` failed: `TS2322` names no lint of `cargo xtask explain`: it is a code of TypeScript's compiler, under which the stage of a TypeScript member reports the compiler's error. — fix: The finding quotes the compiler's message, which explains it; `node_modules/.bin/tsc --project tsconfig.json --noEmit --pretty false` in the member's folder prints it whole; `cargo xtask explain` alone lists every id of the house.".to_owned())
        );
        assert!(
            debugger.as_ref().is_err_and(|line| line
                .contains(": it is a code of oxlint's form, `no-debugger` under `eslint`,")
                && line.contains(
                    "where the code is a rule, oxlint's page for it explains it, `https://oxc.rs/docs/guide/usage/linter/rules/eslint/no-debugger.html`"
                )),
            "{debugger:?}"
        );
        assert!(
            promise.as_ref().is_err_and(|line| line.contains(
                "`https://oxc.rs/docs/guide/usage/linter/rules/typescript/no-floating-promises.html`"
            )),
            "{promise:?}"
        );
        assert!(
            configuration
                .as_ref()
                .is_err_and(|line| !line.contains("a rule of")
                    && line.contains(
                        ": it is a code of oxlint's form, `tsconfig-error` under `typescript`,"
                    )
                    && line.contains("where the code is a rule,")),
            "{configuration:?}"
        );
        assert!(
            other.as_ref().is_err_and(|line| !line.contains(": it is ")
                && line.contains("names no lint of `cargo xtask explain`")),
            "{other:?}"
        );
    }
}
