// SPDX-License-Identifier: Apache-2.0
//! What a `munus send` says it is about, through the line alone: the pairs of the wire's form each
//! option makes, in their order, and the options no one send says together, refused before any
//! call.

use munus_cli::session::Sessions;
use munus_cli::{SystemRandom, Tree};
use serde_json::{Value, json};

use super::given;
use crate::sessions::{Failed, KEY, Place, answered};

/// Returns the program in `place`, whose session is `ana`'s, with no turn open.
fn held(place: &Place) -> Result<Tree, Failed> {
    Sessions::at(&place.state())?.write(&place.session(KEY), &SystemRandom)?;
    place.tree(&[])
}

/// What `send` states after its seat for each way it says what it is about, in the order the wire
/// reads: no turn of the session's is open.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send agent/bo --text status`
/// with `--about task-1`; with that and `--reply-by 7200`; with that, `--joins` and `--turn none`;
/// with `--about task-1 --deadline 9000 --reply-by 7200`; with `--thread message-1`; and with
/// `--context` and a name of two words (§4.1, §4.3). What varies is the options.
///
/// Expected behavior:
/// - the plane is given each act with its pairs in the order of their names, a task and a message
///   each named by its kind and its id, each time as a whole number in a string, and `joins` as
///   `true`.
#[test]
fn a_send_says_what_it_is_about_in_the_wire_s_form() -> Result<(), Failed> {
    let place = Place::new("about")?;
    let tree = held(&place)?;
    let about = json!(["about", ["task", "task-1"]]);
    let cases: [(&[&str], Value); 6] = [
        (&["--about", "task-1"], json!([about])),
        (
            &["--about", "task-1", "--reply-by", "7200"],
            json!([about, ["reply_by", "7200"]]),
        ),
        (
            &[
                "--joins",
                "--about",
                "task-1",
                "--reply-by",
                "7200",
                "--turn",
                "none",
            ],
            json!([
                about,
                ["joins", true],
                ["reply_by", "7200"],
                ["turn", "none"]
            ]),
        ),
        (
            &[
                "--about",
                "task-1",
                "--reply-by",
                "7200",
                "--deadline",
                "9000",
            ],
            json!([about, ["deadline", "9000"], ["reply_by", "7200"]]),
        ),
        (
            &["--thread", "message-1"],
            json!([["about", ["message", "message-1"]]]),
        ),
        (
            &["--context", "release notes"],
            json!([["context", "release notes"]]),
        ),
    ];

    let mut due = Vec::new();
    for (options, pairs) in cases {
        let line = [&["send", "agent/bo", "--text", "status"], options].concat();
        answered(&tree, &line)?;
        let mut declared = vec![json!("agent/bo")];
        declared.extend(pairs.as_array().into_iter().flatten().cloned());
        due.push(Value::from(declared));
    }

    let stated: Vec<Value> = (given(&place)?.into_iter())
        .map(|act| act["declared"].clone())
        .collect();
    assert_eq!(stated, due);
    Ok(())
}

/// Options that no one send says together are refused before anything is sent, and leave no retry.
///
/// Scenario: in a place whose session is `ana`'s, `munus send agent/bo --text status` with each pair
/// of options that say two things of one, or one that rests on another left out: `--about` with
/// `--thread`; `--context` with each; `--joins` and `--reply-by` each alone, and with `--thread`; and
/// `--joins` with each of the task's two ends, and with `--parent`; then with a context of 257
/// characters.
///
/// Expected behavior:
/// - each but the last is refused `invalid_usage`, with the command's template, and the last
///   `invalid_value`;
/// - the plane is given nothing.
#[test]
fn options_no_one_send_says_together_are_refused_before_any_call() -> Result<(), Failed> {
    let place = Place::new("at-odds")?;
    let tree = held(&place)?;
    let long = "c".repeat(257);
    let cases: [&[&str]; 11] = [
        &["--about", "task-1", "--thread", "message-1"],
        &["--about", "task-1", "--context", "trip"],
        &["--thread", "message-1", "--context", "trip"],
        &["--joins"],
        &["--reply-by", "7200"],
        &["--thread", "message-1", "--joins"],
        &["--thread", "message-1", "--reply-by", "7200"],
        &["--about", "task-1", "--joins", "--deadline", "7200"],
        &["--about", "task-1", "--joins", "--within", "60"],
        &["--about", "task-1", "--joins", "--parent", "task-7"],
        &["--context", &long],
    ];

    let mut reasons = Vec::new();
    for options in cases {
        let line = [&["send", "agent/bo", "--text", "status"], options].concat();
        let printed = answered(&tree, &line)?;
        reasons.push(printed["error"]["reason"].clone());
    }

    let mut due = vec![json!("invalid_usage"); 10];
    due.push(json!("invalid_value"));
    assert_eq!(reasons, due);
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// A send that may only join the task it is about is answered with the message that joins it,
/// which is the root of no copies: it offers no wait on that message, as a send to a list does on
/// its own.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send agent/bo --text status
/// --about task-1 --joins`, which the plane answers with the message that joins `task-1` (§4.3,
/// §4.7).
///
/// Expected behavior:
/// - the receipt names one message;
/// - the line offers no next action, and so no wait on that message.
#[test]
fn a_send_that_joins_its_task_is_offered_no_wait_on_its_message() -> Result<(), Failed> {
    let place = Place::new("joined")?;
    let tree = held(&place)?;
    let line = ["send", "agent/bo", "--text", "status", "--about", "task-1"];

    let sent = answered(&tree, &[&line[..], &["--joins"]].concat())?;

    let kinds: Vec<&str> = (sent["result"]["opened"].as_array().into_iter().flatten())
        .filter_map(|fact| fact["kind"].as_str())
        .collect();
    assert_eq!(kinds, ["message"], "{sent}");
    assert_eq!(sent["next_actions"], json!([]), "{sent}");
    Ok(())
}
