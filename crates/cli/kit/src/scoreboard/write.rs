// SPDX-License-Identifier: Apache-2.0
//! The scoreboard's two forms: one line a person reads, and one JSON object an agent reads, in the
//! same order. The JSON says what the line says and, beside it, each run, the name of each
//! invariant not yet counted, and the part of each that counts only in part, counted or not. An
//! invariant that counts only in part is never written as if it were whole: the line gives its
//! part beside its name, wherever it prints the name, and the JSON gives each part once.

use serde_json::{Map, Value, json};

use crate::invariant::{FIRST_RUNG, Invariant};
use crate::journey::{Came, JOURNEYS};
use crate::scoreboard::{Counts, NOT_YET_COUNTED, Run, Scoreboard, TIERS};

impl Scoreboard {
    /// Returns the line a person reads, ended by a newline: the journeys written; what the runs
    /// of each tier came to; where the first rung's invariants stand; then the floors.
    #[must_use]
    pub fn text(&self) -> String {
        let mut parts = vec![format!("munus kit · journeys written {}", JOURNEYS.len())];
        for tier in TIERS {
            parts.push(match self.counts(tier) {
                Some(counts) => format!("{}: {}", tier.word(), counted(counts)),
                None => format!("{}: {NOT_YET_COUNTED}", tier.word()),
            });
        }
        let mut rung = vec![format!("broke {}", listed(&self.broke()))];
        for tier in TIERS
            .into_iter()
            .filter(|tier| self.counts(*tier).is_some())
        {
            rung.push(format!(
                "shown {} {}",
                tier.word(),
                listed(&self.shown(tier))
            ));
        }
        rung.push(format!(
            "{NOT_YET_COUNTED} {}",
            self.not_yet_counted().len()
        ));
        parts.push(format!(
            "the first rung's invariants {}: {}",
            FIRST_RUNG.len(),
            rung.join(", ")
        ));
        let (machine, kernel) = (self.floors.machine, self.floors.kernel);
        let first_rung = self.floors.first_rung.map_or_else(
            || format!("its first-rung part {NOT_YET_COUNTED}"),
            |slice| {
                format!(
                    "in the first rung's slice {} of {} vectors and {} of {} scenarios",
                    slice.vectors.passed,
                    slice.vectors.of,
                    slice.scenarios.passed,
                    slice.scenarios.of
                )
            },
        );
        parts.push(format!(
            "machine floor {} of {} vectors, {first_rung}",
            machine.passed, machine.of
        ));
        parts.push(format!(
            "kernel floor {} of {} vectors",
            kernel.passed, kernel.of
        ));
        format!("{}\n", parts.join(" · "))
    }

    /// Returns the JSON object an agent reads, indented, ended by a newline: what
    /// [`Scoreboard::text`] says, and beside it each run, the name of each invariant not yet
    /// counted, and each part.
    ///
    /// # Errors
    ///
    /// The JSON library's, where it cannot write the object.
    pub fn json(&self) -> Result<String, serde_json::Error> {
        let mut top = Map::new();
        top.insert("journeys_written".to_owned(), json!(JOURNEYS.len()));
        for tier in TIERS {
            let value = self.counts(tier).map_or_else(
                || json!(NOT_YET_COUNTED),
                |counts| {
                    json!({
                        "runs": counts.runs,
                        "held": counts.held,
                        "broke": counts.broke,
                        "not_built": counts.not_built,
                    })
                },
            );
            top.insert(tier.key().to_owned(), value);
        }
        top.insert(
            "runs".to_owned(),
            Value::Array(self.runs.iter().map(run).collect()),
        );
        let mut rung = Map::new();
        rung.insert("invariants".to_owned(), json!(FIRST_RUNG.len()));
        rung.insert("in_part".to_owned(), parts());
        rung.insert("broke".to_owned(), words(&self.broke()));
        for tier in TIERS {
            let shown = self
                .counts(tier)
                .map_or_else(|| json!(NOT_YET_COUNTED), |_| words(&self.shown(tier)));
            rung.insert(format!("shown_{}", tier.key()), shown);
        }
        rung.insert("not_yet_counted".to_owned(), words(&self.not_yet_counted()));
        top.insert("first_rung".to_owned(), Value::Object(rung));
        let (machine, kernel) = (self.floors.machine, self.floors.kernel);
        top.insert(
            "machine_floor".to_owned(),
            json!({
                "passed": machine.passed,
                "of": machine.of,
                "first_rung": self.floors.first_rung.map_or_else(
                    || json!(NOT_YET_COUNTED),
                    |slice| json!({
                        "vectors": {"passed": slice.vectors.passed, "of": slice.vectors.of},
                        "scenarios": {"passed": slice.scenarios.passed, "of": slice.scenarios.of},
                    }),
                ),
            }),
        );
        top.insert(
            "kernel_floor".to_owned(),
            json!({"passed": kernel.passed, "of": kernel.of}),
        );
        serde_json::to_string_pretty(&Value::Object(top)).map(|text| text + "\n")
    }
}

/// Returns what the runs of a tier came to, as the line writes it.
fn counted(counts: Counts) -> String {
    format!(
        "runs {}, held {}, broke {}, not built {}",
        counts.runs, counts.held, counts.broke, counts.not_built
    )
}

/// Returns how many invariants there are, and their names after it where there are any, each with
/// the part of it that counts beside it where it counts only in part.
fn listed(invariants: &[Invariant]) -> String {
    if invariants.is_empty() {
        "0".to_owned()
    } else {
        let names: Vec<String> = invariants.iter().copied().map(named).collect();
        format!("{} ({})", invariants.len(), names.join(", "))
    }
}

/// Returns the invariant's name, and the part of it that counts where it counts only in part.
fn named(invariant: Invariant) -> String {
    let word = invariant.word();
    invariant.part().map_or_else(
        || word.to_owned(),
        |part| format!("{word} (in part: {part})"),
    )
}

/// Returns the part of each invariant of the first rung that counts only in part, by its name, as
/// a JSON object in the list's order.
fn parts() -> Value {
    Value::Object(
        FIRST_RUNG
            .iter()
            .filter_map(|(invariant, _)| {
                let part = invariant.part()?;
                Some((invariant.word().to_owned(), json!(part)))
            })
            .collect(),
    )
}

/// Returns the invariants' names, as a JSON array.
fn words(invariants: &[Invariant]) -> Value {
    Value::Array(
        invariants
            .iter()
            .map(|invariant| json!(invariant.word()))
            .collect(),
    )
}

/// Returns one run as JSON: its journey, tier, what it was run under and what it came to, and
/// where it did not hold, the step and what came.
fn run(run: &Run) -> Value {
    let mut fields = Map::new();
    fields.insert("journey".to_owned(), json!(run.journey.word));
    fields.insert("tier".to_owned(), json!(run.tier.word()));
    fields.insert("under".to_owned(), json!(run.under.word()));
    let (came, at) = match &run.came {
        Came::Held => ("held", None),
        Came::Broke { step, what } => ("broke", Some((step, what))),
        Came::NotBuilt { step, what } => ("not built", Some((step, what))),
    };
    fields.insert("came".to_owned(), json!(came));
    if let Some((step, what)) = at {
        fields.insert("step".to_owned(), json!(step));
        fields.insert("what".to_owned(), json!(what));
    }
    Value::Object(fields)
}
