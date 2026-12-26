// SPDX-License-Identifier: Apache-2.0
//! Leaves whose declaration is not whole, each of which the check `whole` fails.

use serde_json::json;
use wire::Leaf;

use super::{Failed, changed, failed, fine};

/// The check `whole` fails a leaf that leaves out a part of its declaration, or whose arguments
/// are not those its parameters declare.
///
/// Scenario: the program's tree with one more leaf, made right but for its declaration, five times
/// over: with no time limit; with no schema of its parameters; with none of its result; with its
/// parameters and no argument; and with an argument that its parameters give neither a type nor a
/// closed list.
///
/// Expected behavior:
/// - `whole` is among the checks that find each;
/// - the first, the fourth and the last are found by `whole` alone.
#[test]
fn whole_fails_a_leaf_that_leaves_out_a_part_of_its_declaration() -> Result<(), Failed> {
    let found = |change: fn(&mut Leaf)| -> Result<Vec<&'static str>, Failed> {
        Ok(failed(&changed("partial", fine, change)?, "partial"))
    };
    let odd = |leaf: &mut Leaf| {
        let mut parameters = leaf.parameters.clone().unwrap_or_default();
        if let Some(name) = parameters
            .get_mut("properties")
            .and_then(|properties| properties.get_mut("name"))
        {
            *name = json!({ "description": "A name.", "maxLength": 128 });
        }
        leaf.declare(parameters).unwrap();
    };

    let limit = found(|leaf| leaf.timeout_seconds = None)?;
    let parameters = found(|leaf| leaf.parameters = None)?;
    let result = found(|leaf| leaf.result = None)?;
    let arguments = found(|leaf| leaf.arguments = Vec::new())?;
    let argument = found(odd)?;

    for checks in [&limit, &arguments, &argument] {
        assert_eq!(checks, &["whole"]);
    }
    for checks in [&parameters, &result] {
        assert!(checks.contains(&"whole"), "{checks:?}");
    }
    Ok(())
}
