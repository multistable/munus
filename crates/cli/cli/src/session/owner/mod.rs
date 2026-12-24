// SPDX-License-Identifier: Apache-2.0
//! What the space's owner's leaves share and are: the options by which a leaf acts as the owner
//! ([`owning`]); `rule`, by which the owner declares a role; and `doctor`, which checks a space as
//! its owner reads it. Each reaches a running server as a session's start does
//! ([`mod@super::register`]), as the owner, with no session.

pub(super) mod doctor;
pub(super) mod rule;

use serde_json::{Map, Value, json};

use super::key::KEY_LONGEST;
use super::register::reaching;

/// Returns the schemas of the options by which a leaf acts as the space's owner, with no session:
/// `--owner`, and the options by which it reaches a running server ([`reaching`]).
pub(crate) fn owning() -> Map<String, Value> {
    let mut options = Map::from_iter([(
        "owner".to_owned(),
        json!({
            "description": format!("The space's owner, whom the call is made as, and the key the act is kept at while its answer is lost, at most {KEY_LONGEST} characters."),
            "type": "string",
            "minLength": 1,
            "maxLength": KEY_LONGEST
        }),
    )]);
    options.extend(reaching());
    options
}
