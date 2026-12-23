// SPDX-License-Identifier: Apache-2.0
//! The check `effect` against leaves planted in the program's tree: a destructive leaf with and
//! without a plan form applied by its digest, and a leaf whose effect this version does not know.

use serde_json::{Value, json};
use wire::{Effect, Leaf, Open, Text};

use super::{Failed, changed, failed, fine, planted};
use crate::census::valued;

/// The destructive leaves planted, each by its path, the options of its template after its
/// `[<name>]`, and the checks that find it: `--yes` and no plan form; `--plan` alone; `--plan`
/// and an `--apply` that takes no value; and `--plan` and an `--apply` that takes the digest.
const DESTRUCTIVE: [(&str, &str, &[&str]); 4] = [
    ("drop", "[--yes]", &["effect"]),
    ("shown", "[--plan]", &["effect"]),
    ("flagged", "[--plan] [--apply]", &["effect"]),
    ("wipe", "[--plan] [--apply <apply>]", &[]),
];

/// The check `effect` fails a destructive leaf with no plan form applied by its digest, even one
/// that takes `--yes`, passes one with that form, and fails an effect this version does not know.
///
/// Scenario: five leaves, each planted made right in the program's tree but for its effect: the
/// four of [`DESTRUCTIVE`], declared destructive, each option of whose template is a property of
/// its parameters, `apply` a text; and `odd`, whose declared effect is `explode`.
///
/// Expected behavior:
/// - `drop`, `shown` and `flagged` are each found by `effect` alone;
/// - `wipe` is found by no check;
/// - `odd` is found by `effect` alone.
#[test]
fn effect_fails_a_destructive_leaf_with_no_plan_form_and_an_effect_unknown() -> Result<(), Failed> {
    for (path, options, found) in DESTRUCTIVE {
        let tree = changed(path, fine, |leaf| destructive(leaf, path, options))?;
        assert_eq!(failed(&tree, path), found, "{path}");
    }
    let mut declared = serde_json::to_value(planted("odd", fine)?.leaf())?;
    if let Some(effect) = declared.get_mut("effect") {
        *effect = json!("explode");
    }
    let odd: Leaf = serde_json::from_value(declared)?;
    let odd = changed("odd", fine, |leaf| *leaf = odd)?;
    assert_eq!(failed(&odd, "odd"), ["effect"]);
    Ok(())
}

/// The census's rule for an option that takes a value is the reader's: on each planted
/// destructive leaf, `--apply` takes a value by [`valued`] exactly when the reader gives `apply`
/// the value of `--apply=<digest>`.
///
/// Scenario: the four leaves of [`DESTRUCTIVE`], each read on the line `munus <path>
/// --apply=0f1e`.
///
/// Expected behavior:
/// - on `wipe`, both say `--apply` takes a value, and the reader gives `apply` the digest;
/// - on `drop`, `shown` and `flagged`, neither does, and the reader refuses the line.
#[test]
fn the_census_and_the_reader_agree_on_which_apply_takes_a_value() -> Result<(), Failed> {
    let mut agreed = Vec::new();
    for (path, options, _) in DESTRUCTIVE {
        let tree = changed(path, fine, |leaf| destructive(leaf, path, options))?;
        let leaf = tree
            .command(path)
            .ok_or("the tree has the planted leaf")?
            .leaf();
        let census = valued(leaf.template.as_str()).contains(&"--apply".to_owned());
        let read = munus_cli::read(&tree, &[path.to_owned(), "--apply=0f1e".to_owned()])?;
        let given = read.call().and_then(|(_, args)| args.get("apply").cloned());
        assert_eq!(census, given == Some(json!("0f1e")), "{path}");
        agreed.extend(census.then_some(path));
    }
    assert_eq!(agreed, ["wipe"]);
    Ok(())
}

/// Declares `leaf` destructive, at `path`, with the template `munus <path> [<name>] <options>`,
/// each of whose options is a property of its parameters: `apply` a text, and any other a flag.
fn destructive(leaf: &mut Leaf, path: &str, options: &str) {
    leaf.effect = Open::Known(Effect::Destructive);
    let words = options.split_whitespace();
    for name in words.filter_map(|word| word.trim_matches(['[', ']']).strip_prefix("--")) {
        let kind = if name == "apply" { "string" } else { "boolean" };
        if let Some(Value::Object(properties)) = leaf.parameters.get_mut("properties") {
            properties.insert(name.to_owned(), json!({ "type": kind }));
        }
    }
    if let Ok(template) = Text::new(&format!("munus {path} [<name>] {options}")) {
        leaf.template = template;
    }
}
