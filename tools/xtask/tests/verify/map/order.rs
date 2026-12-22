// SPDX-License-Identifier: Apache-2.0
//! The order of the tool's top-level modules, read from its own sources with
//! the reader that `MAP-011` uses: no use against [`xtask::ORDER`], no
//! module that it does not list, and the table of the crate's text in step
//! with it.

use std::collections::BTreeSet;
use std::path::Path;

use xtask::ORDER;
use xtask::map::modules::{graph, tree};
use xtask::system::OsSystem;

/// The crate's own text, whose table states the order.
const ROOT: &str = include_str!("../../../src/lib.rs");

/// Returns the modules that the table of the crate's text names, in its
/// order: the rows under its head, `| Module | Holds |`.
fn tabled() -> Vec<&'static str> {
    ROOT.lines()
        .skip_while(|line| *line != "//! | Module | Holds |")
        .skip(2)
        .map_while(|line| line.strip_prefix("//! | `"))
        .filter_map(|rest| rest.split_once('`').map(|(name, _)| name))
        .collect()
}

/// The tool's top-level modules run in the order of its constant, which lists them all and which its table states.
///
/// Scenario: the tool's own sources as the repository holds them, read from
/// `src/lib.rs` down; the constant `ORDER`, lowest first; and the table of
/// the crate's own text.
///
/// Expected behavior:
/// - every top-level module is in `ORDER`, and `ORDER` names no other;
/// - no use of one top-level module by another, outside a test's module,
///   goes to a module that `ORDER` puts after the one that uses it;
/// - the table names the modules of `ORDER`, one by one, in the same order.
#[test]
fn the_tool_s_top_level_modules_run_in_the_order_of_its_constant_which_its_table_states() {
    let read = tree::read(
        "src/lib.rs",
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &OsSystem::default(),
    );
    let top: BTreeSet<&str> = read
        .modules
        .keys()
        .filter_map(|module| match module.as_slice() {
            [name] => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let ordered: BTreeSet<&str> = ORDER.into_iter().collect();
    let unlisted: Vec<String> = top
        .difference(&ordered)
        .map(|name| format!("`{name}` is in no place of `ORDER` — fix: Add it to `ORDER` and to the table of `src/lib.rs`, after every module it uses and before every module that uses it"))
        .chain(ordered.difference(&top).map(|name| {
            format!("`ORDER` names `{name}`, which is no module — fix: Remove it from `ORDER` and from the table")
        }))
        .collect();
    let rank = |name: &str| ORDER.iter().position(|ordered| *ordered == name);
    let against: Vec<String> = graph::edges(&read)
        .iter()
        .filter_map(|edge| match (edge.from.as_slice(), edge.to.as_slice()) {
            ([from], [to]) if rank(from) < rank(to) => Some((from, to, &edge.at)),
            _ => None,
        })
        .flat_map(|(from, to, at)| {
            at.iter().map(move |(file, line)| {
                format!("{file}:{line}: `{from}` uses `{to}`, which comes after it in `ORDER` — fix: Move what `{from}` needs of `{to}` into `{from}`, or into a module before it, so that the use runs down the order")
            })
        })
        .collect();

    assert_eq!(unlisted, Vec::<String>::new());
    assert_eq!(against, Vec::<String>::new());
    assert_eq!(tabled(), ORDER);
}
