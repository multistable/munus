// SPDX-License-Identifier: Apache-2.0
//! The result's file: written by TOML's writer, an id of the kit's form alone; read for its
//! `not yet` list and its words, which a run is held to.

use std::collections::BTreeMap;

use super::{BINDINGS, NotYet, Result};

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

/// Returns the words the committed file holds, by requirement, each binding's in `BINDINGS`'
/// order.
///
/// # Errors
///
/// The words of a file that is no TOML, or not the file's shape.
pub fn committed(text: &str) -> std::result::Result<BTreeMap<String, Vec<String>>, String> {
    use toml::de::{DeTable, DeValue};
    let document =
        DeTable::parse(text).map_err(|error| format!("the result's file is no TOML: {error}"))?;
    let mut held = BTreeMap::new();
    for (id, row) in document.get_ref() {
        let DeValue::Table(row) = row.get_ref() else {
            return Err(format!(
                "`{}` of the result's file is no table",
                id.get_ref()
            ));
        };
        let words = BINDINGS
            .iter()
            .map(
                |(_, binding)| match row.get(*binding).map(toml::Spanned::get_ref) {
                    Some(DeValue::String(word)) => word.to_string(),
                    _ => String::new(),
                },
            )
            .collect();
        held.insert(id.get_ref().to_string(), words);
    }
    Ok(held)
}

/// Returns the `not yet` list of the committed file `text`: each requirement and binding it reads
/// `not yet`, by exact id, with the row's reason.
///
/// # Errors
///
/// The words of a file that is no TOML, or a `not yet` row with no reason.
pub fn not_yet(text: &str) -> std::result::Result<NotYet, String> {
    use toml::de::{DeTable, DeValue};
    let document =
        DeTable::parse(text).map_err(|error| format!("the result's file is no TOML: {error}"))?;
    let mut list = NotYet::new();
    for (id, row) in document.get_ref() {
        let DeValue::Table(row) = row.get_ref() else {
            continue;
        };
        let why = match row.get("why").map(toml::Spanned::get_ref) {
            Some(DeValue::String(why)) => why.to_string(),
            _ => String::new(),
        };
        for (_, binding) in BINDINGS {
            if let Some(DeValue::String(word)) = row.get(binding).map(toml::Spanned::get_ref)
                && word == "not yet"
            {
                if why.is_empty() {
                    return Err(format!("`{}` reads `not yet` with no reason", id.get_ref()));
                }
                list.insert((id.get_ref().to_string(), binding.to_owned()), why.clone());
            }
        }
    }
    Ok(list)
}

/// Returns each row and binding where the run's `result` departs from the committed file `held`
/// in a way only a change of the file may make: a word other than `pass` the file does not hold.
/// A case that now passes where the file holds another word only shrinks the file, and passes.
#[must_use]
pub fn unheld(result: &Result, held: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut found = Vec::new();
    for (id, words) in result {
        for (at, ((_, binding), word)) in BINDINGS.iter().zip(words).enumerate() {
            let filed = held.get(id).and_then(|row| row.get(at)).map(String::as_str);
            if word.word != "pass" && word.word != "fail" && filed != Some(word.word.as_str()) {
                found.push(format!(
                    "{id} {binding}: `{}`, which the committed file does not hold (it holds {})",
                    word.word,
                    filed.map_or_else(|| "nothing".to_owned(), |filed| format!("`{filed}`"))
                ));
            }
        }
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
        "not yet",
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
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::super::tests::{case, listed};
    use super::super::{NotYet, read};
    use super::{kit_id, not_yet, unheld, written};

    /// The `not yet` list is the committed file's, by exact id and binding, with its reason.
    ///
    /// Scenario: a file with one row `not yet` on both bindings, one `pass`, and one `not yet`
    /// with no reason.
    ///
    /// Expected behavior:
    /// - the first two read into a list of the first row alone, with its reason;
    /// - the third is refused.
    #[test]
    fn the_not_yet_list_is_the_file_s_by_exact_id() {
        let file = "[CORE-LIST-001]\njsonrpc = \"not yet\"\nhttp_json = \"not yet\"\nwhy = \"task lists aren't served yet\"\n\n[CORE-SEND-001]\njsonrpc = \"pass\"\nhttp_json = \"pass\"\n";

        assert_eq!(not_yet(file), Ok(listed(&["CORE-LIST-001"])));
        assert!(not_yet("[CORE-LIST-002]\njsonrpc = \"not yet\"\n").is_err());
    }

    /// A word other than `pass` that the committed file does not hold fails the run, and a case
    /// that now passes only shrinks the file.
    ///
    /// Scenario: a run where one case passes, one reads `doesn't apply` and one `not tested by the
    /// kit`, held to a file that holds `doesn't apply` for the first, nothing for the second, and
    /// `not tested by the kit` for the third.
    ///
    /// Expected behavior:
    /// - the second alone is named, on both bindings, as not in the file.
    #[test]
    fn a_word_the_file_does_not_hold_fails_and_a_pass_only_shrinks_it() {
        let report = json!({ "per_requirement": {
            "CORE-SEND-001": case("PASS"),
            "PUSH-GET-001": case("SKIPPED"),
            "CARD-SIGN-001": { "status": "MANUAL", "transports": {} }
        }});
        let result = read(&report, &NotYet::new()).unwrap_or_default();
        let both = |word: &str| vec![word.to_owned(), word.to_owned()];
        let held = BTreeMap::from([
            ("CORE-SEND-001".to_owned(), both("doesn't apply")),
            ("CARD-SIGN-001".to_owned(), both("not tested by the kit")),
        ]);

        let found = unheld(&result, &held);

        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found.iter().all(|line| line.starts_with("PUSH-GET-001")),
            "{found:?}"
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
        assert!(written(&read(&report, &NotYet::new()).unwrap_or_default(), "").is_err());
    }

    /// The page's sentence on the MUSTs is the committed file's, word for word.
    ///
    /// Scenario: `docs/a2a.md` and `docs/a2a-kit.toml` as committed.
    ///
    /// Expected behavior:
    /// - the page holds the sentence [`super::claim`] makes of the file.
    #[test]
    fn the_page_s_claim_is_the_file_s() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/");
        let file = std::fs::read_to_string(format!("{root}a2a-kit.toml")).unwrap_or_default();
        let page = std::fs::read_to_string(format!("{root}a2a.md")).unwrap_or_default();
        let claim = super::claim(&file).unwrap_or_default();

        assert!(
            page.contains(&claim),
            "docs/a2a.md must say, under Conformance: {claim}"
        );
    }
}
