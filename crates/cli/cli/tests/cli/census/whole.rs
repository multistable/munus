// SPDX-License-Identifier: Apache-2.0
//! The checks of what a leaf declares against what `describe` reads: that its declaration is whole
//! and `describe <path> --full` gives it, and that its path begins with no key of a description.

use munus_cli::{Command, Tree};
use serde_json::json;
use wire::{Argument, Leaf};

use super::checks::{found, value};
use super::{Finding, Given, Run, leaves_of, run};

/// Whole: each leaf declares the schemas of its parameters and of its result, its time limit, and
/// its arguments as its parameters declare them, each of a type or one of a closed list; and
/// `describe <path> --full` gives its declaration, for each leaf whose lines it ran
/// ([`leaves_of`]).
pub(super) fn whole(tree: &Tree, runs: &[Run]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for leaf in leaves_of(tree, runs) {
        let path = leaf.path.as_str();
        findings.extend(unstated(leaf).map(|what| found("whole", path, what.to_owned())));
        let line = format!("describe {path} --full");
        let words = line.split(' ').map(str::to_owned).collect();
        let printed = value(&run(tree, path, words, Given::Example));
        if printed.and_then(|printed| printed.get("result").cloned())
            != Some(json!({ "leaf": leaf }))
        {
            let what = format!("`munus {line}` does not give the leaf's declaration");
            findings.push(found("whole", path, what));
        }
    }
    findings
}

/// Returns what the declaration `leaf` leaves out, or says of an argument otherwise than its
/// parameters do, where it does.
fn unstated(leaf: &Leaf) -> Option<&'static str> {
    let Some(parameters) = &leaf.parameters else {
        return Some("the leaf declares no schema of its parameters");
    };
    if leaf.result.is_none() {
        return Some("the leaf declares no schema of its result");
    }
    if leaf.timeout_seconds.is_none() {
        return Some("the leaf declares no time limit");
    }
    let mut again = leaf.clone();
    if again.declare(parameters.clone()).is_err() || again.arguments != leaf.arguments {
        return Some("the leaf's arguments are not those its parameters declare");
    }
    let says = |argument: &Argument| argument.types().is_empty() == argument.members().is_empty();
    (leaf.arguments.iter().any(says)).then_some("an argument has neither a type nor a closed list")
}

/// The keys: no leaf's path begins with a key that `describe <key> <name>` reads as one.
pub(super) fn keys(tree: &Tree, _: &[Run]) -> Vec<Finding> {
    let read = tree.command("describe").and_then(|describe| {
        let options = describe.leaf().parameters.as_ref()?.get("properties")?;
        options.pointer("/key/enum")?.as_array()
    });
    tree.commands()
        .iter()
        .map(Command::leaf)
        .filter(|leaf| {
            let first = leaf.path.as_str().split(' ').next();
            read.is_none_or(|keys| keys.iter().any(|key| key.as_str() == first))
        })
        .map(|leaf| {
            let what = format!("the path `{}` begins with a key of `describe`", leaf.path);
            found("keys", leaf.path.as_str(), what)
        })
        .collect()
}
