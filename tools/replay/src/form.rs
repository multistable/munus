// SPDX-License-Identifier: Apache-2.0
//! The form of a vector: a file of JSON lines, its head first, then one step a line with what
//! it expects. A line that is not in the form is refused before anything is replayed, with its
//! line and what is wrong.
//!
//! The types below are the form, and the committed schemas, `schemas/line.v1.json` for a line
//! and `schemas/answer.v1.json` for a read's answer, are derived from them by the example
//! `schema`, which `cargo xtask gen` runs. A line is read with them, so a vector that does not
//! meet the schemas is one they refuse. They bind only what the replayer reads: a step's input
//! beside `step`, `do` and `expect`, a head's settings, an entry's fields beyond §1.1's and an
//! answer's keys are passed on as they are, so the format may gain a field there and nothing
//! here changes.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Map, Number, Value};

/// The head of a vector: its first line.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Head {
    /// The vector's name, which is its file's name without `.jsonl`.
    pub vector: String,
    /// The model's test it was recorded from.
    #[serde(default)]
    pub scenario: Option<String>,
    /// What differs from the specification's defaults; `null` is no line.
    #[serde(default)]
    pub settings: Map<String, Value>,
}

/// One step, and what it expects; every other field is the step's input.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Step {
    /// Its number, from 1.
    #[schemars(range(min = 1))]
    pub step: u64,
    /// What it is: `act`, `signal`, `time`, `courier`, `reply` and the rest.
    #[serde(rename = "do")]
    pub what: String,
    /// What it expects.
    pub expect: Expect,
    /// The rest of the step's input, passed to the driver as it is.
    #[serde(flatten)]
    pub input: Map<String, Value>,
}

/// What a step expects.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Expect {
    /// `admitted`, `gated` or `refused` for an act; `ok` or `refused` for any other step.
    pub outcome: String,
    /// The refusal, compared where it is stated.
    #[serde(default)]
    pub refusal: Option<Refusal>,
    /// What the act answers its author, compared where it is stated.
    #[serde(default)]
    pub receipt: Option<Value>,
    /// Every entry the step appended, in order; empty when none.
    pub entries: Vec<Entry>,
    /// The reads whose answer is new or has changed after the step.
    #[serde(default)]
    pub reads: Vec<Read>,
}

/// A refusal: its code, and what else the model gives.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Refusal {
    /// The code (§8.1).
    pub code: String,
    /// The rule, the nearest names, what an id holds, what is left, a full seat's holders, how a plan stopped
    /// waiting.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// One entry, as §1.1 records it.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Entry {
    /// The space's generation.
    pub generation: Number,
    /// Its place in the order.
    pub revision: Number,
    /// The ledger's time.
    pub time: Number,
    /// `plane`, or the principal, the seat and the capacity, each `null` where none is named.
    pub author: Author,
    /// One word of the closed set of acts, or of the closed sum of reactions.
    pub act: String,
    /// What the author stated, in order.
    pub declared: Vec<Value>,
    /// `admitted` or `gated`; `applied` for a reaction.
    pub outcome: String,
    /// For a reaction, the time it was due.
    #[serde(default)]
    pub due: Option<Number>,
    /// For a reaction, the id the plane derives for it.
    #[serde(default)]
    pub id: Option<String>,
    /// Each fact the entry made or changed.
    pub effects: Vec<Effect>,
}

/// An entry's author.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Author {
    /// The plane.
    Plane(PlaneWord),
    /// A principal, as a seat, in a capacity.
    Principal {
        /// The principal.
        principal: Option<String>,
        /// The seat it acted as.
        seat: Option<Value>,
        /// The capacity it named.
        capacity: Option<Value>,
    },
}

/// The word `plane`.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
pub enum PlaneWord {
    /// The plane.
    #[serde(rename = "plane")]
    Plane,
}

/// A fact an entry made or changed.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Effect {
    /// Its kind.
    pub kind: String,
    /// Its id, as a name.
    pub id: Value,
}

/// A read: a query, and its answer as last stated.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub struct Read {
    /// The query.
    pub read: Query,
    /// The answer.
    pub answer: Answer,
}

/// A read's answer: `null` for a thing that does not exist, the fields of a thing, or a list.
/// What a list holds is its read's to say (§13): a head's `{word, fact}` for each thing
/// served, a seat's news with what each is and its mark, a seat's wakes, a measure's `[value,
/// count]`.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Answer {
    /// The thing does not exist.
    Absent(()),
    /// The fields of a thing, those stated compared.
    Fields(Map<String, Value>),
    /// A list, compared item by item, in order.
    List(Vec<Value>),
}

/// A query: one of the kinds of read the page lists, each with its keys and no other.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Value")]
pub enum Query {
    /// `{"task": t}`.
    Task(Value),
    /// `{"set": s}`.
    Set(Value),
    /// `{"hold": h}`.
    Hold(Value),
    /// `{"gated": g}`.
    Gated(Value),
    /// `{"budget": t, "meter": m}`.
    Budget {
        /// The task, or the gated act, that carries it.
        budget: Value,
        /// The meter.
        meter: Value,
    },
    /// `{"head": seat}` or `{"head": {"set": s}}`.
    Head(Value),
    /// `{"news": seat}`.
    News(Value),
    /// `{"door": h}`.
    Door(Value),
    /// `{"turn": u, "registration": h, "incarnation": n}`.
    Turn {
        /// The turn's name.
        turn: Value,
        /// The registration that pulled it.
        registration: Value,
        /// Its incarnation.
        incarnation: Value,
    },
    /// `{"seat": s}`.
    Seat(Value),
    /// `{"wakes": s}`.
    Wakes(Value),
    /// `{"grant": g}`.
    Grant(Value),
    /// `{"measure": kind, "by": field, "absent": how}`.
    Measure {
        /// The declared kind whose open tasks are counted.
        measure: Value,
        /// The field they are grouped by.
        by: Value,
        /// What becomes of a task without the field: `skip` or `own group`.
        absent: Value,
    },
    /// `{"record": r}`.
    Record(Value),
    /// `{"message": m}`.
    Message(Value),
}

/// Each kind of read with the keys of its query, sorted.
const KINDS: [(&str, &[&str]); 15] = [
    ("task", &["task"]),
    ("set", &["set"]),
    ("hold", &["hold"]),
    ("gated", &["gated"]),
    ("budget", &["budget", "meter"]),
    ("head", &["head"]),
    ("news", &["news"]),
    ("door", &["door"]),
    ("turn", &["incarnation", "registration", "turn"]),
    ("seat", &["seat"]),
    ("wakes", &["wakes"]),
    ("grant", &["grant"]),
    ("measure", &["absent", "by", "measure"]),
    ("record", &["record"]),
    ("message", &["message"]),
];

impl Query {
    /// The kind of read, as the page names it: `task`, `budget`, `turn` and the rest.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Task(_) => "task",
            Self::Set(_) => "set",
            Self::Hold(_) => "hold",
            Self::Gated(_) => "gated",
            Self::Budget { .. } => "budget",
            Self::Head(_) => "head",
            Self::News(_) => "news",
            Self::Door(_) => "door",
            Self::Turn { .. } => "turn",
            Self::Seat(_) => "seat",
            Self::Wakes(_) => "wakes",
            Self::Grant(_) => "grant",
            Self::Measure { .. } => "measure",
            Self::Record(_) => "record",
            Self::Message(_) => "message",
        }
    }
}

impl TryFrom<Value> for Query {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        let Value::Object(mut fields) = value else {
            return Err(format!("a query is an object, not `{value}`"));
        };
        let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
        let Some((kind, _)) = KINDS.iter().find(|(_, wanted)| {
            keys.len() == wanted.len() && wanted.iter().all(|key| keys.contains(key))
        }) else {
            let listed: Vec<String> = KINDS
                .iter()
                .map(|(_, wanted)| format!("`{}`", wanted.join("`, `")))
                .collect();
            return Err(format!(
                "a query with the keys `{}` is no kind of read: a query has the keys of one of {}",
                keys.join("`, `"),
                listed.join("; ")
            ));
        };
        let mut take = |key: &str| fields.remove(key).unwrap_or(Value::Null);
        Ok(match *kind {
            "set" => Self::Set(take("set")),
            "hold" => Self::Hold(take("hold")),
            "gated" => Self::Gated(take("gated")),
            "budget" => Self::Budget {
                budget: take("budget"),
                meter: take("meter"),
            },
            "head" => Self::Head(take("head")),
            "news" => Self::News(take("news")),
            "door" => Self::Door(take("door")),
            "turn" => Self::Turn {
                turn: take("turn"),
                registration: take("registration"),
                incarnation: take("incarnation"),
            },
            "seat" => Self::Seat(take("seat")),
            "wakes" => Self::Wakes(take("wakes")),
            "grant" => Self::Grant(take("grant")),
            "measure" => Self::Measure {
                measure: take("measure"),
                by: take("by"),
                absent: take("absent"),
            },
            "record" => Self::Record(take("record")),
            "message" => Self::Message(take("message")),
            _ => Self::Task(take("task")),
        })
    }
}

impl JsonSchema for Query {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Query".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let kinds: Vec<Value> = KINDS
            .iter()
            .map(|(kind, keys)| {
                let properties: Map<String, Value> = keys
                    .iter()
                    .map(|key| ((*key).to_owned(), Value::Bool(true)))
                    .collect();
                serde_json::json!({
                    "description": format!("A read of a {kind}."),
                    "type": "object",
                    "properties": properties,
                    "required": keys,
                    "additionalProperties": false,
                })
            })
            .collect();
        json_schema!({
            "description": "A query: one of the kinds of read the page lists, each with its keys and no other.",
            "oneOf": kinds,
        })
    }
}

/// A line of a vector, for its schema: the head, or a step.
#[derive(JsonSchema)]
#[serde(untagged)]
#[expect(
    dead_code,
    reason = "the type is the schema of a line, and no line is read into it whole"
)]
enum Line {
    Head(Head),
    Step(Box<Step>),
}

/// Each committed schema: the path from the crate's folder, and the schema.
#[must_use]
pub fn schemas() -> [(&'static str, Value); 2] {
    [
        ("schemas/line.v1.json", derive::<Line>()),
        ("schemas/answer.v1.json", derive::<Answer>()),
    ]
}

/// The schema of `T` under the 2020-12 draft, each description on one line.
fn derive<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .with_transform(one_line)
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

/// Puts the description of `schema` and of each schema inside it on one line.
fn one_line(schema: &mut Schema) {
    if let Some(Value::String(description)) = schema.get_mut("description") {
        *description = description.replace('\n', " ");
    }
    schemars::transform::transform_subschemas(&mut one_line, schema);
}

/// A vector, as the replayer reads it: its head, and each step as it was recorded.
#[derive(Clone, Debug)]
pub struct Vector {
    /// Its head.
    pub head: Head,
    /// Its steps, in order.
    pub steps: Vec<Recorded>,
}

/// One step of a vector, as it was recorded.
#[derive(Clone, Debug)]
pub struct Recorded {
    /// The line of the file it is on, from 1.
    pub line: usize,
    /// Its number.
    pub number: u64,
    /// Its input: the line without `step` and `expect`.
    pub input: Map<String, Value>,
    /// What it expects, as it is written.
    pub expect: Map<String, Value>,
}

/// A line that is not in the form: where, and what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The line of the file, from 1.
    pub line: usize,
    /// What is wrong, as a sentence.
    pub what: String,
}

/// Reads a vector from its text: each line that is not blank is JSON, the first in the form
/// of a head, each next in the form of a step, numbered from 1 in order.
///
/// # Errors
///
/// The first line that is not in the form, with what is wrong.
pub fn read(text: &str) -> Result<Vector, Refused> {
    let mut head = None;
    let mut steps = Vec::new();
    for (index, raw) in text
        .lines()
        .enumerate()
        .filter(|(_, raw)| !raw.trim().is_empty())
    {
        let line = index + 1;
        let refused = |what: String| Refused { line, what };
        let value: Value = serde_json::from_str(raw)
            .map_err(|error| refused(format!("The line is not JSON: {error}.")))?;
        if head.is_none() {
            let read = Head::deserialize(&value)
                .map_err(|error| refused(format!("The line is not a vector's head: {error}.")))?;
            head = Some(read);
            continue;
        }
        let step = Step::deserialize(&value)
            .map_err(|error| refused(format!("The line is not a step: {error}.")))?;
        let wanted = u64::try_from(steps.len() + 1).unwrap_or(u64::MAX);
        if step.step != wanted {
            return Err(refused(format!(
                "The step is numbered {}, and the steps are numbered from 1 in order, so it is {wanted}.",
                step.step
            )));
        }
        let (Value::Object(mut input), Some(Value::Object(expect))) =
            (value.clone(), value.get("expect").cloned())
        else {
            return Err(refused(
                "The line is not a step: it holds no object `expect`.".to_owned(),
            ));
        };
        input.shift_remove("step");
        input.shift_remove("expect");
        steps.push(Recorded {
            line,
            number: step.step,
            input,
            expect,
        });
    }
    let head = head.ok_or(Refused {
        line: 1,
        what: "The vector is empty: it holds no head.".to_owned(),
    })?;
    Ok(Vector { head, steps })
}

/// A step's input in its own words: `act <act>`, `signal <signal>`, `read <kind>` for a read
/// that is a step (one that is refused), or what it does.
#[must_use]
pub fn words(step: &Map<String, Value>) -> String {
    let field = |key: &str| step.get(key).and_then(Value::as_str).unwrap_or_default();
    match field("do") {
        "act" => format!("act {}", field("act")),
        "signal" => format!("signal {}", field("signal")),
        "read" => step
            .get("read")
            .cloned()
            .and_then(|query| Query::try_from(query).ok())
            .map_or_else(
                || "read".to_owned(),
                |query| format!("read {}", query.kind()),
            ),
        other => other.to_owned(),
    }
}
