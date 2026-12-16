// SPDX-License-Identifier: Apache-2.0
//! Checks that the map read whole holds together: every listed row, context
//! and layer has its section and no section is unlisted, every name a rule
//! uses is known, imports run downward, and no row may import what it never
//! imports; a tool names another only for its tests, and no tools list each
//! other for their tests, around a circle of any length. A map that fails one
//! of these is not judged by.

mod tools;

use crate::finding::Finding;
use crate::map::table::{Holds, Lines, Listed, Table, fault, quoted};

/// Returns each fault of a map that reads, at its section's line.
#[must_use]
pub fn consistent(table: &Table, listed: &Listed, text: &str, lines: &Lines) -> Vec<Finding> {
    let mut check = Check {
        text,
        lines,
        faults: Vec::new(),
    };
    check.listed(table, listed);
    check.rows(table);
    check.contexts(table);
    check.layers(table);
    check.crates(table);
    check.tools(table);
    check.faults
}

struct Check<'a> {
    text: &'a str,
    lines: &'a Lines,
    faults: Vec<Finding>,
}

impl Check<'_> {
    /// A fault at the start of `section`, such as `row.cli` or `rows`.
    fn refuse(&mut self, section: &str, message: &str, fix: &str) {
        let at = self
            .lines
            .iter()
            .find(|(named, _)| named == section)
            .map_or(0, |(_, at)| *at);
        self.faults.push(fault(self.text, at, message, fix));
    }

    /// Each list names its sections, once each, and each section is listed.
    fn listed(&mut self, table: &Table, names_listed: &Listed) {
        let lists = [
            (
                "rows",
                "row",
                &names_listed.rows,
                names(&table.rows, |row| &row.name),
            ),
            (
                "contexts",
                "context",
                &names_listed.contexts,
                names(&table.contexts, |context| &context.name),
            ),
            (
                "layers",
                "layer",
                &names_listed.layers,
                names(&table.layers, |layer| &layer.name),
            ),
        ];
        for (list, section, listed, sections) in lists {
            for (index, name) in listed.iter().enumerate() {
                if listed.iter().take(index).any(|earlier| earlier == name) {
                    self.refuse(
                        list,
                        &format!("`{list}` names `{name}` twice."),
                        "Name it once.",
                    );
                }
                if !sections.contains(name) {
                    self.refuse(
                        list,
                        &format!(
                            "`{list}` names `{name}`, and the map has no `[{section}.{name}]`."
                        ),
                        &format!("Add `[{section}.{name}]`, or remove `{name}` from `{list}`."),
                    );
                }
            }
            for name in sections.iter().filter(|name| !listed.contains(name)) {
                self.refuse(
                    &format!("{section}.{name}"),
                    &format!("`[{section}.{name}]` is not named in `{list}`."),
                    &format!(
                        "Add `{name}` to `{list}` at its place from the top, or remove the section."
                    ),
                );
            }
        }
    }

    /// A row imports rows at or below it, never what it never imports, and
    /// one row at most holds the contexts.
    fn rows(&mut self, table: &Table) {
        for (depth, row) in table.rows.iter().enumerate() {
            let section = format!("row.{}", row.name);
            for name in row.may_import.iter().chain(&row.never_imports) {
                match table.row(name) {
                    None => self.refuse(
                        &section,
                        &format!("`{}` names `{name}`, which is no row.", row.name),
                        &format!("Name only rows of `rows`: {}.", quoted(&names(&table.rows, |row| &row.name))),
                    ),
                    Some((below, _)) if below < depth && row.may_import.contains(name) => self.refuse(
                        &section,
                        &format!("`{}` may import `{name}`, a row above it, and imports run downward.", row.name),
                        &format!("Remove `{name}` from `may_import` of `{}`.", row.name),
                    ),
                    Some(_) => {}
                }
            }
            for name in row
                .never_imports
                .iter()
                .filter(|name| row.may_import.contains(name))
            {
                self.refuse(
                    &section,
                    &format!(
                        "`{}` may import `{name}`, which it never imports (MAP-003).",
                        row.name
                    ),
                    &format!("Remove `{name}` from `may_import` of `{}`.", row.name),
                );
            }
        }
        let holding: Vec<&str> = table
            .rows
            .iter()
            .filter(|row| row.holds == Holds::Contexts)
            .map(|row| row.name.as_str())
            .collect();
        if holding.len() > 1 || (holding.is_empty() && !table.contexts.is_empty()) {
            self.refuse(
                "rows",
                &format!(
                    "{} rows hold the contexts, and the contexts need one.",
                    holding.len()
                ),
                "Set `holds = \"contexts\"` on exactly one row.",
            );
        }
    }

    /// A context imports only the layers of other contexts.
    fn contexts(&mut self, table: &Table) {
        for context in &table.contexts {
            for (other, layer) in &context.may_import {
                let known = other != &context.name
                    && table.contexts.iter().any(|known| &known.name == other)
                    && table.layer(layer).is_some();
                if !known {
                    self.refuse(
                        &format!("context.{}", context.name),
                        &format!("`{}` may import `{other}.{layer}`, which is no layer of another context.", context.name),
                        "Name another context's layer as `<context>.<layer>`, with names from `contexts` and `layers`.",
                    );
                }
            }
        }
    }

    /// A layer imports layers below it and rows that the contexts may import.
    fn layers(&mut self, table: &Table) {
        let rows = table
            .contexts_row()
            .map_or_else(Vec::new, |row| row.may_import.clone());
        for (depth, layer) in table.layers.iter().enumerate() {
            let section = format!("layer.{}", layer.name);
            for name in &layer.may_import {
                let fits = match table.layer(name) {
                    Some((below, _)) => below > depth,
                    None => rows.contains(name),
                };
                if !fits {
                    self.refuse(
                        &section,
                        &format!("`{}` may import `{name}`, which is neither a layer below it nor a row that the contexts may import.", layer.name),
                        &format!("Name only layers below `{}`, and rows among {}.", layer.name, quoted(&rows)),
                    );
                }
            }
            for name in layer
                .only_imported_by
                .iter()
                .filter(|name| table.row(name).is_none())
            {
                self.refuse(
                    &section,
                    &format!(
                        "`only_imported_by` of `{}` names `{name}`, which is no row.",
                        layer.name
                    ),
                    "Name only rows of `rows`.",
                );
            }
        }
    }

    /// A crate's exception names known contexts and layers.
    fn crates(&mut self, table: &Table) {
        for rule in &table.crates {
            for (context, layer) in &rule.tests_of {
                let known = table.contexts.iter().any(|known| &known.name == context)
                    && layer
                        .as_ref()
                        .is_none_or(|layer| table.layer(layer).is_some());
                if !known {
                    let place = layer
                        .as_ref()
                        .map_or_else(|| context.clone(), |layer| format!("{context}.{layer}"));
                    self.refuse(
                        &format!("crate.{}", rule.name),
                        &format!("`tests_of` of `{}` names `{place}`, which is no context or layer of one.", rule.name),
                        "Name a context, or a context's layer as `<context>.<layer>`.",
                    );
                }
            }
        }
    }
}

fn names<T>(entries: &[T], name: impl Fn(&T) -> &String) -> Vec<String> {
    entries.iter().map(|entry| name(entry).clone()).collect()
}

#[cfg(test)]
mod tests {
    use crate::finding::Finding;
    use crate::map::read::read;
    use crate::map::table::Holds;

    /// The tree's own map.
    const MAP: &str = include_str!("../../../../crates/map.toml");

    /// The `[map]` findings of the tree's map with `old` replaced by `new`.
    pub(super) fn found(old: &str, new: &str) -> Vec<Finding> {
        assert!(MAP.contains(old), "{old}");
        read(&MAP.replacen(old, new, 1)).map_or_else(|found| found, |_| Vec::new())
    }

    /// The `[map]` findings of the tree's map with `old` replaced by `new`, as
    /// `line: message`.
    fn faults(old: &str, new: &str) -> Vec<String> {
        found(old, new)
            .into_iter()
            .map(|finding| format!("{}: {}", finding.line, finding.message))
            .collect()
    }

    /// The tree's map, `crates/map.toml`, reads whole.
    ///
    /// Scenario: the map as the tree holds it.
    ///
    /// Expected behavior:
    /// - it reads, with 7 rows, 5 layers, 2 contexts, 4 crates and 3 tools;
    /// - the row that holds the contexts is `contexts`.
    #[test]
    fn the_tree_s_map_reads_whole() {
        let table = read(MAP).expect("the tree's map reads");

        assert_eq!(table.rows.len(), 7);
        assert_eq!(table.layers.len(), 5);
        assert_eq!(table.contexts.len(), 2);
        assert_eq!(table.crates.len(), 4);
        assert_eq!(table.tools.len(), 4);
        assert_eq!(
            table
                .contexts_row()
                .map(|row| (row.name.as_str(), row.holds)),
            Some(("contexts", Holds::Contexts))
        );
    }

    /// A map that is not TOML is one fault, at its line.
    ///
    /// Scenario: the tree's map, with the header `[row.wire]` left without its
    /// closing bracket.
    ///
    /// Expected behavior:
    /// - the map gives one finding;
    /// - it is at line 47, and its message opens with `The file is not TOML that
    ///   can be read:`.
    #[test]
    fn text_that_is_not_toml_is_one_fault_at_its_line() {
        let found = faults("[row.wire]", "[row.wire");

        assert_eq!(found.len(), 1);
        assert!(
            found[0].starts_with("47: The file is not TOML that can be read:"),
            "{found:?}"
        );
    }

    /// Each fault of a map that reads is one finding, at its section.
    ///
    /// Scenario: the tree's map with one change. What varies is the change: a
    /// key `hold` added to the row `wire`; the row's `holds` given a value that
    /// is not a kind; `hosts` added to what the layer `infrastructure` may
    /// import; `contexts` added to what `cli` may import, which it never
    /// imports; a row `extra` that the list of rows does not name; a context
    /// that may import a layer of its own; a crate's tests that name a
    /// context misspelt; the tool `xtask` in what `replay` may import; and
    /// `replay-machine` in what `replay`'s tests may import, which closes a
    /// circle with `replay` in those of `replay-machine`; a circle of three,
    /// `replay`'s tests taking `xtask` and `xtask`'s taking `replay-machine`,
    /// which no step of one tool alone closes; and `xtask` in what its own
    /// tests may import.
    ///
    /// Expected behavior:
    /// - each change gives one finding, and no other, its message asserted
    ///   whole: `wire` has no key `hold`, at line 50; `holds` is not one of
    ///   `crates`, `itself` and `contexts`, at line 49; `infrastructure` may
    ///   import `hosts`, which is neither a layer below it nor a row that the
    ///   contexts may import, at line 78; `cli` may import `contexts`, which it
    ///   never imports, naming `MAP-003`, at line 31;
    ///   `[row.extra]` is not named in `rows`, at line 60; `search` may import
    ///   `search.domain`, which is no layer of another context, at line 64; and
    ///   `tests_of` of `store-embedded` names `serch`, which is no context or
    ///   layer of one, at line 109; `replay` names the tool `xtask` in
    ///   `may_import`, at line 123; and `replay` and `replay-machine` list
    ///   each other, one finding, at line 123, the section of the first by
    ///   name; the three tools likewise, one finding at line 124, where `replay`'s
    ///   section starts once `xtask`'s holds one more line; and `xtask`
    ///   names itself, at line 120.
    #[test]
    fn each_fault_of_a_map_that_reads_is_one_finding_at_its_section() {
        let cases = [
            (
                "holds = \"itself\"",
                "holds = \"itself\"\nhold = 1",
                "50: `wire` has no key `hold`.",
            ),
            (
                "holds = \"itself\"",
                "holds = \"one\"",
                "49: `holds` is not one of `crates`, `itself` and `contexts`.",
            ),
            (
                "may_import = [\"ports\", \"domain\", \"utils\"]",
                "may_import = [\"ports\", \"domain\", \"utils\", \"hosts\"]",
                "78: `infrastructure` may import `hosts`, which is neither a layer below it nor a row that the contexts may import.",
            ),
            (
                "may_import = [\"cli\", \"wire\", \"utils\"]\nnever_imports = [\"contexts\"]\n\n[row.contexts]",
                "may_import = [\"cli\", \"wire\", \"utils\", \"contexts\"]\nnever_imports = [\"contexts\"]\n\n[row.contexts]",
                "31: `cli` may import `contexts`, which it never imports (MAP-003).",
            ),
            (
                "[context.plane]",
                "[row.extra]\nsays = \"x\"\nholds = \"crates\"\nmay_import = []\n\n[context.plane]",
                "60: `[row.extra]` is not named in `rows`.",
            ),
            (
                "[\"plane.ports\", \"plane.domain\"]",
                "[\"plane.ports\", \"search.domain\"]",
                "64: `search` may import `search.domain`, which is no layer of another context.",
            ),
            (
                "\"plane.api\", \"search\"]",
                "\"plane.api\", \"serch\"]",
                "109: `tests_of` of `store-embedded` names `serch`, which is no context or layer of one.",
            ),
            (
                "may_import = [\"kernel\", \"cel\", \"wire\"]",
                "may_import = [\"kernel\", \"cel\", \"wire\", \"xtask\"]",
                "123: `may_import` of `[tool.replay]` names the tool `xtask`, and a tool imports another in its tests alone.",
            ),
            (
                "may_import = [\"kernel\", \"cel\", \"wire\"]",
                "may_import = [\"kernel\", \"cel\", \"wire\"]\ntests_may_import = [\"replay-machine\"]",
                "123: The tools `replay` and `replay-machine` list each other in `tests_may_import`, around a circle, so that no one of them is tested without the libraries of the others.",
            ),
            (
                "[tool.xtask]\nmay_import = []\n\n[tool.replay]\nmay_import = [\"kernel\", \"cel\", \"wire\"]",
                "[tool.xtask]\nmay_import = []\ntests_may_import = [\"replay-machine\"]\n\n[tool.replay]\nmay_import = [\"kernel\", \"cel\", \"wire\"]\ntests_may_import = [\"xtask\"]",
                "124: The tools `replay`, `replay-machine` and `xtask` list each other in `tests_may_import`, around a circle, so that no one of them is tested without the libraries of the others.",
            ),
            (
                "[tool.xtask]\nmay_import = []",
                "[tool.xtask]\nmay_import = []\ntests_may_import = [\"xtask\"]",
                "120: `tests_may_import` of `[tool.xtask]` names `xtask` itself, and a tool's tests take its own library without naming it.",
            ),
        ];
        for (old, new, expected) in cases {
            assert_eq!(faults(old, new), [expected]);
        }
    }

    /// A missing list is one fault, and stops the checks.
    ///
    /// Scenario: the tree's map with its list `contexts` taken out.
    ///
    /// Expected behavior:
    /// - the one finding is ``The map has no list `contexts`.``, at line 1.
    #[test]
    fn a_missing_list_is_one_fault_and_stops_the_checks() {
        assert_eq!(
            faults("contexts = [\"plane\", \"search\"]\n", ""),
            ["1: The map has no list `contexts`."]
        );
    }
}
