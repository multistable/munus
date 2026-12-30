// SPDX-License-Identifier: Apache-2.0
//! A `munus send` to a list, through the line alone: one word stated as the seat it is to, as
//! before a list could be stated; two or more words, or the lines of `--to-file`, stated first as a
//! list (§4.7); what the plane refuses of a list, or does not build, refused before any call; and
//! what a send to a list, and `again` of one, offers next.

use std::io::Cursor;

use munus_cli::session::Sessions;
use munus_cli::{SystemRandom, Tree, tree_in};
use serde_json::{Value, json};

use super::{given, refused};
use crate::sessions::{Failed, KEY, Place, answered};

/// The form a send to a list takes, as a refusal of a list's usage names it.
const LISTED: &str = "munus send [<to>…] [--to-file <to_file>] --text <text> [--context <context>] [--within <within>] [--deadline <deadline>] [--plan [--expires-in <expires_in>]] [--turn <turn>] [--parent <parent>] [--as <as>]";

/// Returns the program in `place`, whose session is `ana`'s, with no turn open, beside the files
/// `files`, each by its name with what it holds.
fn held(place: &Place, files: &[(&str, &str)]) -> Result<Tree, Failed> {
    Sessions::at(&place.state())?.write(&place.session(KEY), &SystemRandom)?;
    for (name, text) in files {
        std::fs::write(place.root().join(name), text)?;
    }
    place.tree(&[])
}

/// Returns the line `send <words> --text status`.
fn send<'w>(words: &[&'w str]) -> Vec<&'w str> {
    [&["send"], words, &["--text", "status"]].concat()
}

/// One word is stated as the seat the message is to, and two or more words, or the lines of a file
/// or of standard input, first as a list in their order.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send ... --text status` to
/// `agent/bo`; to `agent/bo agent/cy`; with `--to-file seats.txt`, which holds those two; with
/// `--to-file one.txt`, which holds `agent/bo` alone; and with `--to-file -`, standard input
/// holding `agent/cy` on a line ended `\r\n`, a blank line and ` agent/bo ` (§4.7).
///
/// Expected behavior:
/// - the one word is the act's first value, a text, and the act is made as it was before a list
///   could be stated;
/// - each other act states its list first, in the order given, a file's line read without the space
///   around it and a blank line left out, and one line still a list;
/// - each line's arguments are echoed as given: the words under `to`, the file under `to_file`.
#[test]
fn a_send_states_one_word_as_its_seat_and_more_or_a_file_as_a_list() -> Result<(), Failed> {
    let place = Place::new("listed")?;
    let tree = held(&place, &[("one.txt", "agent/bo\n")])?;
    let piped = tree_in(
        place
            .world(&[])
            .reading(Cursor::new("agent/cy\r\n\n agent/bo \n")),
    )?;
    let lines: [(&Tree, Vec<&str>); 4] = [
        (&tree, send(&["agent/bo", "agent/cy"])),
        (&tree, send(&["--to-file", "seats.txt"])),
        (&tree, send(&["--to-file", "one.txt"])),
        (&piped, send(&["--to-file", "-"])),
    ];

    let mut echoed = vec![answered(&tree, &send(&["agent/bo"]))?["args"].clone()];
    for (tree, line) in &lines {
        echoed.push(answered(tree, line)?["args"].clone());
    }

    let made = json!({ "act": "send", "as": { "seat": "agent/ana" }, "content": "status", "under": { "hold": "hold-0", "incarnation": "1" } });
    let stated = |first: Value| {
        let mut act = made.clone();
        act["declared"] = json!([first]);
        act
    };
    assert_eq!(
        given(&place)?,
        [
            stated(json!("agent/bo")),
            stated(json!(["agent/bo", "agent/cy"])),
            stated(json!(["agent/bo", "agent/cy"])),
            stated(json!(["agent/bo"])),
            stated(json!(["agent/cy", "agent/bo"])),
        ]
    );
    assert_eq!(
        echoed,
        [
            json!({ "to": "agent/bo", "text": "status" }),
            json!({ "to": ["agent/bo", "agent/cy"], "text": "status" }),
            json!({ "to_file": "seats.txt", "text": "status" }),
            json!({ "to_file": "one.txt", "text": "status" }),
            json!({ "to_file": "-", "text": "status" }),
        ]
    );
    Ok(())
}

/// What the plane refuses of a list, an address it cannot read and a file that cannot be read are
/// refused before any call, and leave no retry.
///
/// Scenario: in a place whose session is `ana`'s and that has no standard input, `munus send ...
/// --text status` to `agent/bo agent/bo`; with `--to-file twice.txt`, which names `agent/bo`
/// twice; to `agent/bo agent/cy agent/cy agent/bo`; to `agent/bo deadline`; with `--to-file odd.txt`, which holds `agent/bo` and `deadline`;
/// with `--to-file nowhere.txt`, which is not there; with `--to-file -`; with `--to-file none.txt`,
/// which holds a blank line and no address; to `agent/bo` with `--to-file seats.txt` too; and to no
/// address at all.
///
/// Expected behavior:
/// - the repeats are refused `selection_repeats`, naming the address given twice whose second
///   mention comes first, `agent/bo`, `agent/bo` then `agent/cy`; and the file of no address
///   `empty_selection` (§4.7);
/// - `deadline` is refused `invalid_value`, as an address `<role>/<key>`, named as `<to>` and as
///   `--to-file`; the missing file and the missing input as files this user can read;
/// - words beside a file, and no address, are refused `invalid_usage`, with the command's template;
/// - the plane is given nothing.
#[test]
fn what_a_list_cannot_be_is_refused_before_any_call() -> Result<(), Failed> {
    let place = Place::new("unlisted")?;
    let files = [
        ("twice.txt", "agent/bo\nagent/bo\n"),
        ("odd.txt", "agent/bo\ndeadline\n"),
    ];
    let tree = held(&place, &files)?;
    let lines: [&[&str]; 10] = [
        &["agent/bo", "agent/bo"],
        &["--to-file", "twice.txt"],
        &["agent/bo", "agent/cy", "agent/cy", "agent/bo"],
        &["agent/bo", "deadline"],
        &["--to-file", "odd.txt"],
        &["--to-file", "nowhere.txt"],
        &["--to-file", "-"],
        &["--to-file", "none.txt"],
        &["agent/bo", "--to-file", "seats.txt"],
        &[],
    ];

    let mut seen = Vec::new();
    for words in lines {
        seen.push(refused(&answered(&tree, &send(words))?));
    }

    let address = "an address `<role>/<key>` of at most 128 characters";
    let readable = format!(
        "a file that this user can read, of at most {} bytes, that holds one address a line; `-` reads standard input",
        wire::BODY_BOUND
    );
    let invalid = |option: &str, value: &str, expected: &str| {
        (
            json!("invalid_value"),
            json!({ "option": option, "value": value, "expected": expected }),
        )
    };
    let usage = (
        json!("invalid_usage"),
        json!({ "usage": "munus send [<to>…] [--to-file <to_file>] --text <text> [--about <about>] [--reply-by <reply_by>] [--joins] [--thread <thread>] [--context <context>] [--within <within>] [--deadline <deadline>] [--plan [--expires-in <expires_in>]] [--turn <turn>] [--parent <parent>] [--wake] [--as <as>]" }),
    );
    let repeats = |at: &str| (json!("selection_repeats"), json!({ "address": at }));
    assert_eq!(
        seen,
        [
            repeats("agent/bo"),
            repeats("agent/bo"),
            repeats("agent/cy"),
            invalid("<to>", "deadline", address),
            invalid("--to-file", "deadline", address),
            invalid("--to-file", "nowhere.txt", &readable),
            invalid("--to-file", "-", &readable),
            (json!("empty_selection"), json!({})),
            usage.clone(),
            usage,
        ]
    );
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// One address not written `<role>/<key>` is refused before any call, in the words an address of a
/// list gets, naming `<to>`: the line's own word, and never the act's field the plane would name.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send ana --text status`
/// (§1.1, §4.7).
///
/// Expected behavior:
/// - the line is refused `invalid_value`, its option `<to>`, its value `ana`, and what it expects
///   an address `<role>/<key>` of at most 128 characters, in exit class 2, a usage refusal;
/// - the plane is given nothing.
#[test]
fn one_address_not_written_as_a_seat_is_refused_before_any_call() -> Result<(), Failed> {
    let place = Place::new("one-odd")?;
    let tree = held(&place, &[])?;
    let line = send(&["ana"])
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();

    let answered = munus_cli::answer(
        &tree,
        &line,
        &munus_cli::Settings::default(),
        &munus_cli::SystemClock,
    )?;
    let output: Value = serde_json::from_str(&answered.output().line()?)?;

    assert_eq!(
        refused(&output),
        (
            json!("invalid_value"),
            json!({
                "option": "<to>",
                "value": "ana",
                "expected": "an address `<role>/<key>` of at most 128 characters",
            }),
        )
    );
    assert_eq!(answered.output().exit_class().number(), 2);
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// A list beside an option that names what one address is owed, its task, its thread or its wake,
/// is refused for its usage before any call, naming the option: a send to more than one address
/// wakes no one in this version (§4.7; §8.4, rule 7).
///
/// Scenario: in a place whose session is `ana`'s, `munus send agent/bo agent/cy --text status`
/// with `--wake`; with `--about task-1`; with that and `--reply-by 7200`; with that and `--joins`;
/// with `--reply-by 7200` alone; with `--thread message-1`; and with `--wake` then `--thread
/// message-1`; then `--to-file one.txt --wake`, a list of one line.
///
/// Expected behavior:
/// - each is refused `invalid_usage`, its usage the form a send to a list takes, which names none
///   of those options;
/// - each names its `option` as the line spells it: `--wake`, `--about` thrice, beside
///   `--reply-by` and `--joins` too, `--reply-by`, `--thread`, `--thread` again, which the template
///   names before `--wake`, and `--wake`;
/// - the plane is given nothing.
#[test]
fn a_list_beside_what_one_address_is_owed_is_refused_for_its_usage() -> Result<(), Failed> {
    let place = Place::new("owed")?;
    let tree = held(&place, &[("one.txt", "agent/bo\n")])?;
    let two = ["agent/bo", "agent/cy"];
    let lines: [Vec<&str>; 8] = [
        [&two[..], &["--wake"]].concat(),
        [&two[..], &["--about", "task-1"]].concat(),
        [&two[..], &["--about", "task-1", "--reply-by", "7200"]].concat(),
        [&two[..], &["--about", "task-1", "--joins"]].concat(),
        [&two[..], &["--reply-by", "7200"]].concat(),
        [&two[..], &["--thread", "message-1"]].concat(),
        [&two[..], &["--wake", "--thread", "message-1"]].concat(),
        vec!["--to-file", "one.txt", "--wake"],
    ];

    let mut seen = Vec::new();
    for words in &lines {
        seen.push(refused(&answered(&tree, &send(words))?));
    }

    let options = [
        "--wake",
        "--about",
        "--about",
        "--about",
        "--reply-by",
        "--thread",
        "--thread",
        "--wake",
    ];
    let usage = |option: &str| {
        let details = json!({ "usage": LISTED, "option": option });
        (json!("invalid_usage"), details)
    };
    assert_eq!(seen, options.map(usage).to_vec());
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// A send to a long list offers one next action, the read now of the message its receipt names,
/// whatever the list's length, so that its line does not grow with the list; run back, the program
/// takes it.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send --to-file seats.txt
/// --text status`, the file holding 300 addresses, `agent/k000` to `agent/k299`, which the plane
/// answers with their message, `message-1`, the root of their copies (§4.7); then the line of its
/// next action.
///
/// Expected behavior:
/// - the receipt names the message alone, and the line one next action alone, `munus wait
///   message-1 --seconds 0`, saying that it reads now what became of each address: its task, by
///   its id, and where it stands;
/// - that line is refused neither for its usage nor as an unknown name.
#[test]
fn a_send_to_a_long_list_offers_one_next_action_the_read_now_of_its_message() -> Result<(), Failed>
{
    let place = Place::new("long")?;
    let seats = (0..300).map(|key| format!("agent/k{key:03}"));
    let seats = seats.collect::<Vec<_>>().join("\n");
    let tree = held(&place, &[("seats.txt", &seats)])?;

    let sent = answered(&tree, &send(&["--to-file", "seats.txt"]))?;
    let next = sent["next_actions"].as_array().cloned().unwrap_or_default();
    let command = next.first().and_then(|next| next["command"].as_str());
    let words =
        crate::census::words_of(command.ok_or("a next action")?).ok_or("a line of munus")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let taken = refused(&answered(&tree, &words)?);

    let opened = sent["result"]["opened"].as_array().map(Vec::len);
    assert_eq!(opened, Some(1), "the message alone: {sent}");
    assert_eq!(
        next,
        [json!({
            "command": "munus wait message-1 --seconds 0",
            "description": "Read now what became of each address: its task, by its id, and where it stands"
        })]
    );
    assert!(
        !["invalid_usage", "unknown_name"].contains(&taken.0.as_str().unwrap_or_default()),
        "{taken:?}"
    );
    Ok(())
}

/// A list of one address, a file of one line or standard input of one, is answered as a server
/// answers it, with its one task, and offered the wait on that task, as one word is.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send --text status` with
/// `--to-file one.txt`, the file holding `agent/bo` alone; with `--to-file -`, standard input holding
/// that one line; and to the word `agent/opens`, which the plane answers with its task (§4.7: a
/// selection of one opens one task, and its receipt names it).
///
/// Expected behavior:
/// - each send is offered one next action alone, `munus wait task-1`, the wait on its task.
#[test]
fn a_list_of_one_address_is_offered_the_wait_on_its_task_as_one_word_is() -> Result<(), Failed> {
    let place = Place::new("one")?;
    let tree = held(&place, &[("one.txt", "agent/bo\n")])?;
    let piped = tree_in(place.world(&[]).reading(Cursor::new("agent/bo\n")))?;
    let lines: [(&Tree, Vec<&str>); 3] = [
        (&tree, send(&["--to-file", "one.txt"])),
        (&piped, send(&["--to-file", "-"])),
        (&tree, send(&["agent/opens"])),
    ];

    let mut offered = Vec::new();
    for (tree, line) in &lines {
        offered.push(answered(tree, line)?["next_actions"].clone());
    }

    let wait = json!([{
        "command": "munus wait task-1",
        "description": "Wait until the task has ended, and read its answer"
    }]);
    assert_eq!(offered, [wait.clone(), wait.clone(), wait]);
    Ok(())
}

/// A send to a list whose answer was lost, sent again by `again`, is offered what the send offers:
/// the read now of the message its receipt names.
///
/// Scenario: in a place whose session `ana` holds no open turn, `munus send agent/once agent/bo
/// --text status`, whose first answer the stand-in plane loses, so that the session keeps the act;
/// then `munus again <id>` of that act, which the plane answers with the list's message,
/// `message-1` (§4.7).
///
/// Expected behavior:
/// - the send is refused `unsure`, naming the act's id;
/// - `again` prints the receipt, naming `message-1`, and one next action, `munus wait message-1
///   --seconds 0`, in the words the send offers it.
#[test]
fn a_send_to_a_list_sent_again_is_offered_the_read_now_of_its_message() -> Result<(), Failed> {
    let place = Place::new("again")?;
    let tree = held(&place, &[])?;

    let lost = answered(&tree, &send(&["agent/once", "agent/bo"]))?;
    let id = (lost["error"]["details"]["id"].as_str()).ok_or("the act's id")?;
    let again = answered(&tree, &["again", id])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    let opened = json!([{ "kind": "message", "fact": "message-1" }]);
    assert_eq!(again["result"]["opened"], opened, "{again}");
    assert_eq!(
        again["next_actions"],
        json!([{
            "command": "munus wait message-1 --seconds 0",
            "description": "Read now what became of each address: its task, by its id, and where it stands"
        }]),
        "{again}"
    );
    Ok(())
}

/// A send to more addresses than a line holds as words is refused before any call, naming the bound
/// on a line's words and its value, and its next action is `send`'s help, whose template names
/// `--to-file`; the same list in a file is sent.
///
/// Scenario: in a place whose session is `ana`'s, `munus send` to 62 addresses, `agent/k0` to
/// `agent/k61`, with `--text status`, 65 words after the program's name; then `--to-file
/// many.txt`, the file holding the same 62 addresses.
///
/// Expected behavior:
/// - the first is refused `invalid_usage`, its details `send`'s template and `words`, 64;
/// - its one next action is `munus send --help`;
/// - the plane is given one act, the second's, stating the 62 addresses in their order.
#[test]
fn a_send_to_more_addresses_than_a_line_holds_says_the_bound() -> Result<(), Failed> {
    let place = Place::new("many")?;
    let addresses: Vec<String> = (0..62).map(|key| format!("agent/k{key}")).collect();
    let tree = held(&place, &[("many.txt", &addresses.join("\n"))])?;
    let words: Vec<&str> = addresses.iter().map(String::as_str).collect();

    let worded = answered(&tree, &send(&words))?;
    answered(&tree, &send(&["--to-file", "many.txt"]))?;

    assert_eq!(
        refused(&worded),
        (
            json!("invalid_usage"),
            json!({ "usage": "munus send [<to>…] [--to-file <to_file>] --text <text> [--about <about>] [--reply-by <reply_by>] [--joins] [--thread <thread>] [--context <context>] [--within <within>] [--deadline <deadline>] [--plan [--expires-in <expires_in>]] [--turn <turn>] [--parent <parent>] [--wake] [--as <as>]", "words": "64" })
        )
    );
    assert_eq!(worded["next_actions"][0]["command"], "munus send --help");
    let given = given(&place)?;
    assert_eq!(given.len(), 1);
    assert_eq!(given[0]["declared"][0], json!(addresses));
    Ok(())
}
