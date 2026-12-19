// SPDX-License-Identifier: Apache-2.0
//! A warning of `config check` ([`Warning`]): what it says of settings it passes that may not do
//! what their author meant, with what to change, if anything. A warning changes nothing that is
//! admitted. `config check` gives them as a list, `config.warnings`; the `warning` of the start's
//! line, `server.ready`, stays a text of its own.
//!
//! The settings give one kind today ([`of`]): an issuer named with no `org`, whose tokens are taken
//! as a workload's, so that the checks a platform's tokens meet are not made of them.

use serde_json::{Value, json};

use super::settings::{Issuer, Settings};

/// A warning: the setting it is of, what it says of it, and what to change, if anything.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::Warning;
///
/// let warning = Warning {
///     setting: "identity.issuers".to_owned(),
///     says: "The issuer at place 0, of the prefix `eks`, names no `org`.".to_owned(),
///     fix: "Nothing is needed for a workload's tokens.".to_owned(),
/// };
/// assert_eq!(warning.value()["setting"], "identity.issuers");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// The setting it is of, by its path, as `settings_refused` and `config show` name it.
    pub setting: String,
    /// What it says of the setting; of one of a list, which one, by its place, counted from 0, and
    /// the value that names it.
    pub says: String,
    /// What to change, if anything, and when nothing is needed.
    pub fix: String,
}

impl Warning {
    /// Returns its value, as a command's output writes it.
    #[must_use]
    pub fn value(&self) -> Value {
        json!({ "setting": self.setting, "says": self.says, "fix": self.fix })
    }

    /// Returns the schema of a list of warnings, as a command's result holds it.
    #[must_use]
    pub fn listed() -> Value {
        let text = |what: &str| json!({ "type": "string", "minLength": 1, "description": what });
        json!({
            "type": "array",
            "description": "What the command says of what it passed that may not do what its author meant; given only where there is one, and changing nothing that is admitted.",
            "items": {
                "type": "object",
                "properties": {
                    "setting": text("The setting it is of, by its path, as `settings_refused` and `config show` name it."),
                    "says": text("What it says of the setting; of one of a list, which one, by its place, counted from 0, and the value that names it."),
                    "fix": text("What to change, if anything, and when nothing is needed.")
                },
                "required": ["setting", "says", "fix"]
            }
        })
    }
}

/// Returns the warnings that `settings` give, in the order of their settings: one for each issuer
/// of `identity.issuers` named with no `org`.
#[must_use]
pub fn of(settings: &Settings) -> Vec<Warning> {
    (settings.issuers().iter().enumerate())
        .filter(|(_, issuer)| issuer.unchecked())
        .map(|(place, issuer)| unchecked(place, issuer))
        .collect()
}

/// Returns the warning of `issuer`, at `place` of `identity.issuers`, named with no `org`.
fn unchecked(place: usize, issuer: &Issuer) -> Warning {
    let [org, kind, run] = Issuer::UNCHECKED;
    Warning {
        setting: "identity.issuers".to_owned(),
        says: format!(
            "The issuer at place {place}, of the prefix `{}`, names no `org`, so its tokens are taken as a workload's, which assert nothing: `{org}` and `{kind}` are not checked, and `{run}` is neither checked nor asserted, so a guard that counts by `{run}` counts all of an agent's runs as one.",
            issuer.prefix
        ),
        fix: "If its tokens are a person's, an operator's or a run's, add `org`, the space's organisation, which they must name, so that each is checked; if they are a workload's, as a cluster's, nothing is needed.".to_owned(),
    }
}
