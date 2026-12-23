// SPDX-License-Identifier: Apache-2.0
//! The check `effect` against leaves planted in the program's tree: a destructive leaf with and
//! without a plan form applied by its digest, and a leaf whose effect this version does not know.

use serde_json::{Value, json};
use wire::{Effect, Leaf, Open, Text};

use super::{Failed, changed, failed, fine, planted};

/// The check `effect` fails a destructive leaf with no plan form applied by its digest, even one
/// that takes `--yes`, passes one with that form, and fails an effect this version does not know.
///
/// Scenario: four leaves, each planted made right in the program's tree but for its effect:
/// `drop`, declared destructive, whose template takes `--yes` and neither `--plan` nor
/// `--apply`; `shown`, declared destructive, whose template takes `--plan` alone; `wipe`,
/// declared destructive, whose template takes `--plan` and `--apply` with a digest; each option
/// a property of its parameters; and `odd`, whose declared effect is `explode`.
///
/// Expected behavior:
/// - `drop` and `shown` are each found by `effect` alone;
/// - `wipe` is found by no check;
/// - `odd` is found by `effect` alone.
#[test]
fn effect_fails_a_destructive_leaf_with_no_plan_form_and_an_effect_unknown() -> Result<(), Failed> {
    for (path, options, found) in [
        ("drop", "[--yes]", vec!["effect"]),
        ("shown", "[--plan]", vec!["effect"]),
        ("wipe", "[--plan] [--apply <apply>]", vec![]),
    ] {
        let template = Text::new(&format!("munus {path} [<name>] {options}"))?;
        let tree = changed(path, fine, |leaf| destructive(leaf, template))?;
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

/// Declares `leaf` destructive, with the template `template`, each of whose options is a property
/// of its parameters: `apply` a text, and any other a flag.
fn destructive(leaf: &mut Leaf, template: Text) {
    leaf.effect = Open::Known(Effect::Destructive);
    let words = template.as_str().split_whitespace();
    for name in words.filter_map(|word| word.trim_matches(['[', ']']).strip_prefix("--")) {
        let kind = if name == "apply" { "string" } else { "boolean" };
        if let Some(Value::Object(properties)) = leaf.parameters.get_mut("properties") {
            properties.insert(name.to_owned(), json!({ "type": kind }));
        }
    }
    leaf.template = template;
}
