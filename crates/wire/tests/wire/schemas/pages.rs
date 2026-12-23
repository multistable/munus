// SPDX-License-Identifier: Apache-2.0
//! The reference pages of the registry, as Markdown: one for each reason, at
//! `docs/reasons/<reason>.md`, and their index, at `docs/reasons.md`. The example `reasons`
//! includes this file and writes them. A page says only what the registry holds, so that it and
//! `describe <reason>` never disagree; it names no address, since a problem's `type` gives the
//! page's from `Problem::PAGES`. Each citation of the specification, `§6.7`, links to its
//! heading in `docs/spec/kernel.md`, and one that names no heading is refused.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use munus_wire::{Code, Reason};

/// The anchor of each section of the specification, by its number, as `6.7`.
pub type Anchors = BTreeMap<String, String>;

/// Returns the anchor of each numbered heading of the specification `spec`, by its number: the
/// heading's words in lower case, each space a `-`, and every character but a letter, a digit,
/// `-` and `_` left out, as the portal and the forge both spell it.
pub fn anchors(spec: &str) -> Anchors {
    spec.lines()
        .filter_map(|line| {
            let heading = line.trim_start_matches('#');
            (heading.len() < line.len()).then_some(heading.trim())
        })
        .filter_map(|heading| {
            let number = heading.split(' ').next()?.trim_end_matches('.');
            let numbered = !number.is_empty()
                && number
                    .split('.')
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
            numbered.then(|| (number.to_owned(), slug(heading)))
        })
        .collect()
}

/// Returns the anchor of a heading.
fn slug(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// Returns `text` with each citation of the specification, `§6.7`, a link to its heading under
/// `spec`, the specification's path from the page; or what names no heading.
fn cited(text: &str, spec: &str, anchors: &Anchors) -> Result<String, String> {
    let mut parts = text.split('§');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(part.len());
        let (span, tail) = part.split_at_checked(end).unwrap_or((part, ""));
        let number = span.trim_end_matches('.');
        let stops = span.strip_prefix(number).unwrap_or_default();
        let anchor = anchors.get(number).ok_or_else(|| {
            format!("`§{number}` names no heading of the specification, `docs/spec/kernel.md`")
        })?;
        let _ = write!(out, "[§{number}]({spec}#{anchor}){stops}{tail}");
    }
    Ok(out)
}

/// Returns `reason`'s reference page: what happened, its code and exit class, who can clear it,
/// its causes, what to do, and the keys of its details, each citation of the specification a link to `spec`,
/// the specification's page as the reason's page reaches it.
///
/// # Errors
///
/// What a citation names that the specification has no heading for.
pub fn page(reason: Reason, anchors: &Anchors, spec: &str) -> Result<String, String> {
    let link = |text: &str| cited(text, spec, anchors);
    let code = reason.code();
    let class = code.exit_class();
    let mut page = format!("# {}\n\n{}\n\n", reason.name(), link(reason.message())?);
    let meaning = code.meaning();
    let mut letters = meaning.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_lowercase)
        .collect();
    let _ = writeln!(
        page,
        "Its code is `{}`: {first}{} A command that meets it ends with exit class {}, {}.\n",
        code.name(),
        letters.as_str(),
        class.number(),
        class.meaning(),
    );
    let answers = reason.answers();
    let _ = writeln!(
        page,
        "**Who can clear it:** `{}`. {}\n",
        answers.name(),
        answers.meaning()
    );
    let _ = writeln!(page, "## Causes\n\n{}\n", link(reason.causes())?);
    let _ = writeln!(page, "## What to do\n\n{}\n", link(reason.fix())?);
    page.push_str("## Details\n\n");
    if reason.details().is_empty() && reason.also().is_empty() {
        page.push_str("A refusal for this reason carries no details.\n\n");
    } else if !reason.details().is_empty() {
        page.push_str("A refusal for this reason carries these keys in its `details`:\n\n");
        page.push_str("| Key | What it holds |\n|---|---|\n");
        for (key, meaning) in reason.details() {
            let _ = writeln!(page, "| `{key}` | {} |", cell(&link(meaning)?));
        }
        page.push('\n');
    }
    if !reason.also().is_empty() {
        page.push_str(if reason.details().is_empty() {
            "A refusal for this reason declares no key, and carries these in its `details`:\n\n"
        } else {
            "It also carries, beyond the keys it declares:\n\n"
        });
        page.push_str("| Key | What it holds |\n|---|---|\n");
        for (key, meaning) in reason.also() {
            let _ = writeln!(page, "| `{key}` | {} |", cell(&link(meaning)?));
        }
        page.push('\n');
    }
    let _ = write!(
        page,
        "## See also\n\n- `munus describe {}` gives the same entry, from the program you run.\n- [Every reason](../reasons.md), with each code and exit class.\n",
        reason.name(),
    );
    Ok(page)
}

/// Returns the index of the reasons' pages: each code with its exit class and meaning, then each
/// reason by name, with its code and its message, each citation of the specification a link to
/// `spec`, the specification's page as the index reaches it.
///
/// # Errors
///
/// What a citation names that the specification has no heading for.
pub fn index(anchors: &Anchors, spec: &str) -> Result<String, String> {
    let mut index = String::from(INTRODUCTION);
    index.push_str("| Code | Exit class | What it means |\n|---|---|---|\n");
    for code in Code::ALL {
        let _ = writeln!(
            index,
            "| `{}` | {} | {} |",
            code.name(),
            code.exit_class().number(),
            cell(code.meaning()),
        );
    }
    index.push_str("\n## Reasons\n\n| Reason | Code | What happened |\n|---|---|---|\n");
    let mut reasons = Reason::ALL.to_vec();
    reasons.sort_by_key(|reason| reason.name());
    for reason in reasons {
        let _ = writeln!(
            index,
            "| [`{name}`](reasons/{name}.md) | `{}` | {} |",
            reason.code().name(),
            cell(&cited(reason.message(), spec, anchors)?),
            name = reason.name(),
        );
    }
    Ok(index)
}

/// What the index says before its tables.
const INTRODUCTION: &str = "# Reasons

Every refusal that munus gives names its reason, and its code, which sets the exit class that a command ends with. Each reason has a page here, which says what happened, its causes, what to do and what the refusal's details carry. `munus describe <reason>` gives the same entry from the program you run. These pages are written from the registry of reasons by `cargo xtask gen`: edit the registry, never a page.

## Codes and exit classes

";

/// `text` as a cell of a table: a `|` in it is escaped, so that it stays one cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use munus_wire::{Code, Reason};

    use super::Anchors;

    /// The anchors of the specification's sections that the registry cites, as its headings
    /// give them.
    fn anchors() -> Anchors {
        super::anchors(include_str!("../../../../../docs/spec/kernel.md"))
    }

    /// A reason's page holds each of its registry's texts once, under its heading.
    ///
    /// Scenario: the page of `invalid_value`, whose details declare three keys, of `hops`, which
    /// declares none, and of `full`, which also carries `holders`.
    ///
    /// Expected behavior:
    /// - the page opens with the reason's name, then its message;
    /// - it states the code with its meaning, and the exit class with its own;
    /// - it says who can clear it, the reason's member, with the member's meaning;
    /// - its causes follow `## Causes`, its fix `## What to do`;
    /// - each declared key is a row of the details' table, and a reason with none says so;
    /// - each key it also carries is a row of a table of its own, which a reason with none lacks,
    ///   and a reason that declares none but carries some never says it carries no details;
    /// - it links to the index by its relative path.
    #[test]
    fn a_page_holds_each_text_of_its_reason_under_its_heading() {
        let reason = Reason::InvalidValue;
        let page = super::page(reason, &anchors(), "kernel.md").unwrap();
        assert!(page.starts_with(&format!("# invalid_value\n\n{}\n", reason.message())));
        assert!(page.contains(
            "Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage."
        ));
        assert!(page.contains(
            "**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.\n"
        ));
        assert!(page.contains(&format!("## Causes\n\n{}\n", reason.causes())));
        assert!(page.contains(&format!("## What to do\n\n{}\n", reason.fix())));
        for (key, meaning) in reason.details() {
            assert!(page.contains(&format!("| `{key}` | {meaning} |")), "{key}");
        }
        assert!(page.contains("](../reasons.md)"));
        let hops = super::page(Reason::Hops, &anchors(), "kernel.md").unwrap();
        assert!(hops.contains("carries no details."));
        assert!(hops.contains("**Who can clear it:** `owner`. Whoever holds the power"));
        let full = super::page(Reason::Full, &anchors(), "kernel.md").unwrap();
        for (key, meaning) in Reason::Full.also() {
            assert!(full.contains(&format!("| `{key}` | {meaning} |")), "{key}");
        }
        assert!(full.contains("declares no key, and carries these in its `details`:"));
        assert!(!full.contains("carries no details"));
        assert!(
            !super::page(Reason::Repeat, &anchors(), "kernel.md")
                .unwrap()
                .contains("also carries")
        );
    }

    /// The index links to one page for each reason, and names each code.
    ///
    /// Scenario: the index, against `Reason::ALL` and `Code::ALL`.
    ///
    /// Expected behavior:
    /// - the index links each reason's page exactly once, and no other page;
    /// - each code's name stands in a row of its own.
    #[test]
    fn the_index_links_one_page_for_each_reason() {
        let index = super::index(&anchors(), "kernel.md").unwrap();
        let linked: Vec<&str> = index
            .split("](reasons/")
            .skip(1)
            .map(|rest| rest.split(".md)").next().unwrap_or_default())
            .collect();
        let wanted: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
        assert_eq!(linked.len(), wanted.len());
        assert_eq!(linked.into_iter().collect::<BTreeSet<_>>(), wanted);
        for code in Code::ALL {
            assert!(
                index.contains(&format!("| `{}` |", code.name())),
                "{code:?}"
            );
        }
    }

    /// A `|` in a text stays inside its cell.
    ///
    /// Scenario: a text holding a `|`.
    ///
    /// Expected behavior:
    /// - the `|` is written `\|`.
    #[test]
    fn a_bar_in_a_text_stays_inside_its_cell() {
        assert_eq!(super::cell("a | b"), "a \\| b");
    }

    /// A citation of the specification is a link to its heading, and one that names no heading
    /// is refused.
    ///
    /// Scenario: headings numbered `6.7` and `12.`, and texts citing `§6.7`, `§12`, a section
    /// at the end of a sentence, and `§99`, which no heading has.
    ///
    /// Expected behavior:
    /// - each heading's anchor is its words in lower case, spaces as `-`, with no punctuation;
    /// - `§6.7` and `§12` become links, and a full stop after a citation stays outside it;
    /// - `§99` is refused, naming it.
    #[test]
    fn a_citation_is_a_link_to_its_heading_and_one_of_no_heading_is_refused() {
        let anchors = super::anchors("# Title\n### 6.7 The default guards\n## 12. Words\ntext\n");
        assert_eq!(
            anchors.get("6.7").map(String::as_str),
            Some("67-the-default-guards")
        );
        assert_eq!(anchors.get("12").map(String::as_str), Some("12-words"));
        assert_eq!(
            super::cited("A guard (§6.7), see §12.", "s.md", &anchors),
            Ok(
                "A guard ([§6.7](s.md#67-the-default-guards)), see [§12](s.md#12-words)."
                    .to_owned()
            )
        );
        assert!(
            super::cited("(§99)", "s.md", &anchors)
                .unwrap_err()
                .contains("`§99`")
        );
    }

    /// Every citation that the registry's texts make names a heading of the specification.
    ///
    /// Scenario: the page of each reason of `Reason::ALL` and the index, written against the
    /// specification as it stands.
    ///
    /// Expected behavior:
    /// - each is written, and none is refused for a citation.
    #[test]
    fn every_citation_of_the_registry_names_a_heading() {
        let anchors = anchors();
        for reason in Reason::ALL {
            assert!(
                super::page(*reason, &anchors, "kernel.md").is_ok(),
                "{reason:?}"
            );
        }
        assert!(super::index(&anchors, "kernel.md").is_ok());
    }
}
