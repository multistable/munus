// SPDX-License-Identifier: Apache-2.0
//! The reference pages of the registry, as Markdown: one for each reason, at
//! `docs/reasons/<reason>.md`, and their index, at `docs/reasons.md`. The example `reasons`
//! includes this file and writes them. A page says only what the registry holds, so that it and
//! `describe <reason>` never disagree; it names no address, since a problem's `type` gives the
//! page's from `Problem::PAGES`.

use std::fmt::Write as _;

use munus_wire::{Code, Reason};

/// Returns `reason`'s reference page: what happened, its code and exit class, its causes, what
/// to do, and the keys of its details.
pub fn page(reason: Reason) -> String {
    let code = reason.code();
    let class = code.exit_class();
    let mut page = format!("# {}\n\n{}\n\n", reason.name(), reason.message());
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
    let _ = writeln!(page, "## Causes\n\n{}\n", reason.causes());
    let _ = writeln!(page, "## What to do\n\n{}\n", reason.fix());
    page.push_str("## Details\n\n");
    if reason.details().is_empty() && reason.also().is_empty() {
        page.push_str("A refusal for this reason carries no details.\n\n");
    } else if !reason.details().is_empty() {
        page.push_str("A refusal for this reason carries these keys in its `details`:\n\n");
        page.push_str("| Key | What it holds |\n|---|---|\n");
        for (key, meaning) in reason.details() {
            let _ = writeln!(page, "| `{key}` | {} |", cell(meaning));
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
            let _ = writeln!(page, "| `{key}` | {} |", cell(meaning));
        }
        page.push('\n');
    }
    let _ = write!(
        page,
        "## See also\n\n- `munus describe {}` gives the same entry, from the program you run.\n- [Every reason](../reasons.md), with each code and exit class.\n",
        reason.name(),
    );
    page
}

/// Returns the index of the reasons' pages: each code with its exit class and meaning, then each
/// reason by name, with its code and its message.
pub fn index() -> String {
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
            cell(reason.message()),
            name = reason.name(),
        );
    }
    index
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

    /// A reason's page holds each of its registry's texts once, under its heading.
    ///
    /// Scenario: the page of `invalid_value`, whose details declare three keys, of `pair`, which
    /// declares none, and of `full`, which also carries `holders`.
    ///
    /// Expected behavior:
    /// - the page opens with the reason's name, then its message;
    /// - it states the code with its meaning, and the exit class with its own;
    /// - its causes follow `## Causes`, its fix `## What to do`;
    /// - each declared key is a row of the details' table, and a reason with none says so;
    /// - each key it also carries is a row of a table of its own, which a reason with none lacks,
    ///   and a reason that declares none but carries some never says it carries no details;
    /// - it links to the index by its relative path.
    #[test]
    fn a_page_holds_each_text_of_its_reason_under_its_heading() {
        let reason = Reason::InvalidValue;
        let page = super::page(reason);
        assert!(page.starts_with(&format!("# invalid_value\n\n{}\n", reason.message())));
        assert!(page.contains(
            "Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage."
        ));
        assert!(page.contains(&format!("## Causes\n\n{}\n", reason.causes())));
        assert!(page.contains(&format!("## What to do\n\n{}\n", reason.fix())));
        for (key, meaning) in reason.details() {
            assert!(page.contains(&format!("| `{key}` | {meaning} |")), "{key}");
        }
        assert!(page.contains("](../reasons.md)"));
        assert!(super::page(Reason::Pair).contains("carries no details."));
        let full = super::page(Reason::Full);
        for (key, meaning) in Reason::Full.also() {
            assert!(full.contains(&format!("| `{key}` | {meaning} |")), "{key}");
        }
        assert!(full.contains("declares no key, and carries these in its `details`:"));
        assert!(!full.contains("carries no details"));
        assert!(!super::page(Reason::Pair).contains("also carries"));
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
        let index = super::index();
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
}
