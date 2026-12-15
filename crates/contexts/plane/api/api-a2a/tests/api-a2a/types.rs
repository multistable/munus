// SPDX-License-Identifier: Apache-2.0
//! A2A's own types, held to what munus writes by them and to A2A's own text: each value an answer of
//! the edge may hold is read and written back as the same value, so that a new version of them that
//! lost one fails here; so is each JSON example of A2A's specification, or its mend beside it where
//! the crate does not carry it as written; and each key of all these is a field that A2A's protobuf
//! file declares (`tests/a2a-v1.0.1`, vendored).

use std::collections::{BTreeMap, BTreeSet};

use a2a::{
    AgentCapabilities, AgentCard, AgentCardSignature, AgentInterface, Artifact, CancelTaskRequest,
    GetTaskRequest, JsonRpcRequest, JsonRpcResponse, ListTasksRequest, ListTasksResponse, Message,
    Part, SecurityScheme, SendMessageRequest, SendMessageResponse, StreamResponse,
    SubscribeToTaskRequest, Task, TaskStatus, TypedDetail,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One value, as A2A writes it.
#[derive(Debug, Deserialize)]
struct Case {
    /// What it is.
    #[serde(rename = "case")]
    name: String,
    /// The type it is of.
    #[serde(rename = "type")]
    of: String,
    /// The value.
    json: Value,
}

/// Returns `value`, read from its text as a `T` and written back as a text.
fn through<T: DeserializeOwned + Serialize>(value: &Value) -> Result<Value, serde_json::Error> {
    let read: T = serde_json::from_str(&value.to_string())?;
    serde_json::from_str(&serde_json::to_string(&read)?)
}

/// Every value munus needs is carried whole by A2A's own types.
///
/// Scenario: the values of `carried.ndjson`, one a line: a task in each state, its status with a
/// message and with none, each kind of part with everything a part may have, a message and an
/// artifact with every field, cards with each of their fields, and the calls that read a task.
///
/// Expected behavior:
/// - each is written back as the same value of JSON;
/// - there are 36 of them, of eight types.
#[test]
fn every_value_munus_needs_is_carried_whole() {
    let cases: Vec<Case> = include_str!("carried.ndjson")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();

    let mut types: Vec<&str> = Vec::new();
    for Case { name, of, json } in &cases {
        let back = match of.as_str() {
            "AgentCard" => through::<AgentCard>(json),
            "Artifact" => through::<Artifact>(json),
            "GetTaskRequest" => through::<GetTaskRequest>(json),
            "Message" => through::<Message>(json),
            "Part" => through::<Part>(json),
            "SecurityScheme" => through::<SecurityScheme>(json),
            "Task" => through::<Task>(json),
            "TaskStatus" => through::<TaskStatus>(json),
            other => panic!("`{other}` is no type the edge writes"),
        };
        assert_eq!(back.unwrap(), *json, "{name}");
        if !types.contains(&of.as_str()) {
            types.push(of);
        }
    }
    assert_eq!((cases.len(), types.len()), (36, 8));
}

/// A2A's protobuf file, of version 1.0.1.
const PROTO: &str = include_str!("../a2a-v1.0.1/a2a.proto");

/// The JSON examples of A2A's specification, of version 1.0.1, as `examples.json` holds them.
const EXAMPLES: &str = include_str!("../a2a-v1.0.1/examples.json");

/// One example of A2A's specification.
#[derive(Debug, Deserialize)]
struct Example {
    /// Where it is in the specification.
    source: String,
    /// The type it is read as.
    #[serde(rename = "type")]
    of: String,
    /// The part of it that is of that type, as a JSON pointer; none where it is all of it.
    #[serde(default)]
    part: String,
    /// Its text, as written.
    text: String,
    /// The value the crate carries, where it does not carry the example as written.
    mended: Option<Value>,
    /// What the example lacks, where it is mended.
    why: Option<String>,
}

impl Example {
    /// Returns the value the example writes, where its text is JSON.
    fn value(&self) -> Option<Value> {
        let whole: Value = serde_json::from_str(&self.text).ok()?;
        whole.pointer(&self.part).cloned()
    }
}

/// Returns `value`, read as the type of A2A's named `of` and written back.
fn carried(of: &str, value: &Value) -> Result<Value, serde_json::Error> {
    match of {
        "AgentCapabilities" => through::<AgentCapabilities>(value),
        "AgentCard" => through::<AgentCard>(value),
        "AgentCardSignature" => through::<AgentCardSignature>(value),
        "AgentInterface" => through::<AgentInterface>(value),
        "Artifact" => through::<Artifact>(value),
        "CancelTaskRequest" => through::<CancelTaskRequest>(value),
        "GetTaskRequest" => through::<GetTaskRequest>(value),
        "JsonRpcRequest" => through::<JsonRpcRequest>(value),
        "JsonRpcResponse" => through::<JsonRpcResponse>(value),
        "ListTasksRequest" => through::<ListTasksRequest>(value),
        "ListTasksResponse" => through::<ListTasksResponse>(value),
        "Message" => through::<Message>(value),
        "Part" => through::<Part>(value),
        "SecurityScheme" => through::<SecurityScheme>(value),
        "SendMessageRequest" => through::<SendMessageRequest>(value),
        "SendMessageResponse" => through::<SendMessageResponse>(value),
        "StreamResponse" => through::<StreamResponse>(value),
        "SubscribeToTaskRequest" => through::<SubscribeToTaskRequest>(value),
        "Task" => through::<Task>(value),
        "TaskStatus" => through::<TaskStatus>(value),
        "TypedDetail" => through::<TypedDetail>(value),
        other => panic!("`{other}` is no type of A2A's this test reads"),
    }
}

/// Each JSON example of A2A's specification is carried whole by A2A's own types, or, where the
/// example lacks what the protobuf or the crate requires, is not, and its mend beside it is.
///
/// Scenario: the 54 examples of `examples.json`, vendored from the specification of 1.0.1 with
/// their text as written: of cards, tasks, messages, parts, sends, streams, lists and the calls of
/// JSON-RPC; 15 of them with a mend and why, some for two reasons: nine lack a field the protobuf
/// or the crate requires, three are no JSON as written, three cut a file's bytes short with `...`,
/// and three are of version 0.3's form.
///
/// Expected behavior:
/// - each example with no mend is written back as the same value of JSON;
/// - each with one is no JSON, is refused, or comes back other than it was, says why, and its mend
///   is written back as the same value.
#[test]
fn each_example_of_a2a_s_specification_is_carried_or_mended_beside_it() {
    let examples: Vec<Example> = serde_json::from_str(EXAMPLES).unwrap();

    for example in &examples {
        let as_written = example.value();
        let back = as_written.as_ref().map(|value| carried(&example.of, value));
        let whole = match (&as_written, &back) {
            (Some(value), Some(Ok(back))) => back == value,
            (Some(_) | None, Some(Err(_)) | None) | (None, Some(Ok(_))) => false,
        };
        match (&example.mended, &example.why) {
            (None, None) => assert!(whole, "{}: {back:?}", example.source),
            (Some(mended), Some(why)) => {
                assert!(
                    !whole && !why.is_empty(),
                    "{} is carried as written",
                    example.source
                );
                let back = carried(&example.of, mended);
                assert_eq!(back.as_ref().ok(), Some(mended), "{}", example.source);
            }
            (Some(_), None) | (None, Some(_)) => panic!("{} is half mended", example.source),
        }
    }
    let mended = examples.iter().filter(|example| example.mended.is_some());
    assert_eq!((examples.len(), mended.count()), (54, 15));
}

/// Returns each message of the protobuf file `proto`, with the name of each of its fields as JSON
/// writes it, in lower camel case; a comment is no part of what it reads.
fn fields(proto: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut within: Vec<(String, usize)> = Vec::new();
    let mut depth = 0_usize;
    for line in proto.lines() {
        let line = line.split("//").next().unwrap_or_default().trim();
        if let Some(rest) = line.strip_prefix("message ") {
            let name = rest.trim_end_matches('{').trim().to_owned();
            within.push((name, depth + 1));
        } else if let (Some((message, _)), Some((typed, _))) = (within.last(), line.split_once('='))
            && !line.starts_with("option ")
            && !line.starts_with("reserved")
        {
            let name = typed.split_whitespace().last().unwrap_or_default();
            let camel: String = (name.split('_').enumerate())
                .map(|(n, word)| match (n, word.chars().next()) {
                    (0, _) | (_, None) => word.to_owned(),
                    (_, Some(first)) => first.to_uppercase().chain(word.chars().skip(1)).collect(),
                })
                .collect();
            found.entry(message.clone()).or_default().insert(camel);
        }
        depth += line.matches('{').count();
        depth = depth.saturating_sub(line.matches('}').count());
        while within.last().is_some_and(|(_, opened)| depth < *opened) {
            within.pop();
        }
    }
    found
}

/// Each key the edge writes by A2A's types, and each of the specification's examples as the crate
/// carries it, is a field that A2A's protobuf file declares for its message.
///
/// Scenario: the protobuf file of 1.0.1, vendored, read for each message and its fields; the 36
/// values of `carried.ndjson` and the 54 examples, each as written or as mended, whose type is a
/// message of the file.
///
/// Expected behavior:
/// - the file declares a task, a message, a part and a card with the fields of version 1.0;
/// - each key of each value is a field of its message.
#[test]
fn each_key_of_what_the_edge_writes_is_a_field_of_a2a_s_protobuf() {
    let declared = fields(PROTO);
    let cases: Vec<Case> = include_str!("carried.ndjson")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let examples: Vec<Example> = serde_json::from_str(EXAMPLES).unwrap();
    let values = (cases.iter())
        .map(|case| (case.of.clone(), case.json.clone(), case.name.clone()))
        .chain(examples.iter().filter_map(|example| {
            let value = example.mended.clone().or_else(|| example.value())?;
            Some((example.of.clone(), value, example.source.clone()))
        }));

    let mut read = 0;
    for (of, value, name) in values {
        let (Some(fields), Some(keys)) = (declared.get(&of), value.as_object()) else {
            continue;
        };
        read += 1;
        for key in keys.keys() {
            assert!(
                fields.contains(key),
                "{name}: `{key}` is no field of `{of}`"
            );
        }
    }
    let part = [
        "text",
        "raw",
        "url",
        "data",
        "metadata",
        "filename",
        "mediaType",
    ];
    assert_eq!(
        declared.get("Part"),
        Some(&part.map(str::to_owned).into_iter().collect())
    );
    for (message, field) in [
        ("Task", "contextId"),
        ("Message", "messageId"),
        ("AgentCard", "supportedInterfaces"),
    ] {
        assert!(declared[message].contains(field), "{message} {field}");
    }
    assert!(read > 60, "{read}");
}
