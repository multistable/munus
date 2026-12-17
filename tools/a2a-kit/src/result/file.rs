// SPDX-License-Identifier: Apache-2.0
//! The result's file: written by TOML's writer, an id of the kit's form alone; read for its
//! words, which a run is held to.

use std::collections::BTreeMap;

use super::{BINDINGS, Result};

/// Returns whether `id` is in the kit's own form: upper-case words of letters and `_`, then `-`
/// and digits or upper-case letters, a lower-case letter at its end at most, as `CORE-MULTI-001a`.
#[must_use]
pub(crate) fn kit_id(id: &str) -> bool {
    let mut parts = id.split('-');
    let first = parts.next().unwrap_or_default();
    let named = !first.is_empty()
        && first
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte == b'_');
    let rest: Vec<&str> = parts.collect();
    let last = rest.len().saturating_sub(1);
    named
        && !rest.is_empty()
        && rest.iter().enumerate().all(|(at, part)| {
            let body = if at == last {
                part.strip_suffix(|letter: char| letter.is_ascii_lowercase())
                    .unwrap_or(part)
            } else {
                part
            };
            !body.is_empty()
                && body
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        })
}

/// Returns the result as the file writes it, by TOML's own writer: a table of each requirement,
/// its word on each binding, and the reason where a word needs one.
///
/// # Errors
///
/// The words of a requirement whose id is not in the kit's form ([`kit_id`]).
pub fn written(result: &Result, header: &str) -> std::result::Result<String, String> {
    use toml_writer::TomlWrite as _;
    let mut out = String::from(header);
    for (id, words) in result {
        if !kit_id(id) {
            return Err(format!(
                "the report names a requirement `{id}`, which is no id of the kit's form"
            ));
        }
        let mut reasons: Vec<&str> = words
            .iter()
            .map(|word| word.reason.as_str())
            .filter(|reason| !reason.is_empty())
            .collect();
        reasons.dedup();
        let why = reasons.join("; ");
        let wrote = out
            .newline()
            .and_then(|()| out.open_table_header())
            .and_then(|()| out.key(id.as_str()))
            .and_then(|()| out.close_table_header())
            .and_then(|()| out.newline())
            .and_then(|()| {
                let level = words.first().map_or("", |word| word.level.as_str());
                out.key("level")?;
                out.keyval_sep()?;
                out.value(level)?;
                out.newline()
            })
            .and_then(|()| {
                BINDINGS
                    .iter()
                    .zip(words)
                    .try_for_each(|((_, binding), word)| {
                        out.key(*binding)?;
                        out.keyval_sep()?;
                        out.value(word.word.as_str())?;
                        out.newline()
                    })
            })
            .and_then(|()| {
                if why.is_empty() {
                    return Ok(());
                }
                out.key("why")?;
                out.keyval_sep()?;
                out.value(why.as_str())?;
                out.newline()
            });
        wrote.map_err(|error| error.to_string())?;
    }
    Ok(out)
}

/// Returns where `written`, the file a run would write, and `committed`, the file as it is
/// committed, differ, line by line: each line of one that the other lacks, marked `-` where it is
/// the committed file's and `+` where it is the run's. None where the two are the same bytes.
#[must_use]
pub fn differs(written: &str, committed: &str) -> Vec<String> {
    if written == committed {
        return Vec::new();
    }
    // Each table by its header, the head before the first one under "".
    let tables = |text: &str| {
        let mut tables: Vec<(String, Vec<String>)> = vec![(String::new(), Vec::new())];
        for line in text.lines() {
            if line.starts_with('[') {
                tables.push((line.to_owned(), Vec::new()));
            } else if let Some((_, lines)) = tables.last_mut() {
                lines.push(line.to_owned());
            }
        }
        tables
    };
    let (ours, theirs) = (tables(written), tables(committed));
    let find = |all: &[(String, Vec<String>)], header: &str| {
        all.iter()
            .find(|(name, _)| name == header)
            .map(|(_, lines)| lines.clone())
    };
    let mut found = Vec::new();
    for (header, lines) in &theirs {
        match find(&ours, header) {
            None => found.push(format!("-{header}")),
            Some(run) => {
                for line in lines.iter().filter(|line| !run.contains(line)) {
                    found.push(format!("{header} -{line}"));
                }
                for line in run.iter().filter(|line| !lines.contains(line)) {
                    found.push(format!("{header} +{line}"));
                }
            }
        }
    }
    for (header, _) in ours
        .iter()
        .filter(|(header, _)| find(&theirs, header).is_none())
    {
        found.push(format!("+{header}"));
    }
    if found.is_empty() {
        found.push("the same lines, in another order or with other line endings".to_owned());
    }
    found
}

/// Returns the sentence `docs/a2a.md` says of the MUSTs, from the committed file `text`: how many
/// of the kit's requirements are MUSTs, and, over both bindings, how many words of each kind they
/// read. A test holds the page to it, so the page's claim never outlives the file.
///
/// # Errors
///
/// The words of a file that is no TOML.
pub fn claim(text: &str) -> std::result::Result<String, String> {
    use toml::de::{DeTable, DeValue};
    let document =
        DeTable::parse(text).map_err(|error| format!("the result's file is no TOML: {error}"))?;
    let (mut musts, mut counts) = (0, BTreeMap::<String, usize>::new());
    for row in document.get_ref().values() {
        let DeValue::Table(row) = row.get_ref() else {
            continue;
        };
        if !matches!(row.get("level").map(toml::Spanned::get_ref), Some(DeValue::String(level)) if level == "MUST")
        {
            continue;
        }
        musts += 1;
        for (_, binding) in BINDINGS {
            if let Some(DeValue::String(word)) = row.get(binding).map(toml::Spanned::get_ref) {
                *counts.entry(word.to_string()).or_default() += 1;
            }
        }
    }
    let words = [
        "pass",
        "departure",
        "doesn't apply",
        "not tested by the kit",
        "fail",
    ]
    .iter()
    .map(|word| format!("{} {word}", counts.get(*word).copied().unwrap_or_default()))
    .collect::<Vec<_>>()
    .join(", ");
    Ok(format!(
        "Of the kit's {musts} MUST requirements, each judged on both bindings ({} in all): {words}.",
        musts * BINDINGS.len()
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::read;
    use super::super::tests::case;
    use super::{differs, kit_id, written};

    /// The run's file and the committed one are held whole: any line apart is shown, and the
    /// same bytes are none.
    ///
    /// Scenario: a file; the same file; one whose `why` names another test; one whose word moved
    /// from `pass`.
    ///
    /// Expected behavior:
    /// - the same file differs in nothing;
    /// - each other shows its line, as the committed file has it and as the run would write it.
    #[test]
    fn the_run_s_file_and_the_committed_one_are_held_whole() {
        let ours = "[A-1]\nlevel=\"MUST\"\njsonrpc=\"pass\"\nwhy=\"t::a\"\n";

        assert_eq!(differs(ours, ours), Vec::<String>::new());
        assert_eq!(
            differs(ours, &ours.replace("t::a", "t::b")),
            ["[A-1] -why=\"t::b\"", "[A-1] +why=\"t::a\""]
        );
        assert_eq!(
            differs(ours, &ours.replace("\"pass\"", "\"doesn't apply\"")),
            [
                "[A-1] -jsonrpc=\"doesn't apply\"",
                "[A-1] +jsonrpc=\"pass\""
            ]
        );
    }

    /// The file is written by TOML's writer, an id of the kit's form alone.
    ///
    /// Scenario: ids of the kit's form, and some that are not, one with a `"` in it; then a
    /// result that names that one.
    ///
    /// Expected behavior:
    /// - the kit's forms are taken and the others are not;
    /// - the result that names it is not written.
    #[test]
    fn only_an_id_of_the_kit_s_form_is_written() {
        for id in ["CORE-MULTI-001a", "HTTP_JSON-ERR-001", "CARD-SIGN-004"] {
            assert!(kit_id(id), "{id}");
        }
        for id in ["core-send-001", "X\"]-1", "CORE", "CORE--1"] {
            assert!(!kit_id(id), "{id}");
        }
        let report = json!({ "per_requirement": { "X\"]-1": case("PASS") } });
        assert!(
            written(
                &read(&report, &super::super::skips::Skips::new()).unwrap_or_default(),
                ""
            )
            .is_err()
        );
    }

    /// The page's sentence on the MUSTs is the committed file's, word for word.
    ///
    /// Scenario: `docs/a2a.md` and `docs/a2a-kit.toml` as committed.
    ///
    /// Expected behavior:
    /// - the page holds the sentence [`super::claim`] makes of the file.
    #[test]
    fn the_page_s_claim_is_the_file_s() {
        let file = include_str!("../../../../docs/a2a-kit.toml");
        let page = include_str!("../../../../docs/a2a.md");
        let claim = super::claim(file).unwrap_or_default();

        assert!(
            page.contains(&claim),
            "docs/a2a.md must say, under Conformance: {claim}"
        );
    }
}
