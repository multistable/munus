// SPDX-License-Identifier: Apache-2.0
//! A send for one of several tasks a turn fetched, through the built program against a running
//! munus (§10): refused where it names none of them, by a refusal whose next action shows the
//! option that names one; admitted once it does; and refused by the program itself where it also
//! says that it may only join a task.

use serde_json::Value;

use super::planned::{next, ran, seated};
use super::{Place, opened, served};

/// A session refused `parent_unnamed` finds `--parent` where the refusal's next action leads, and
/// its send lands once it names one of the tasks its turn fetched.
///
/// Scenario: a running munus whose owner declares the role `agent`; `ana`, `bo` and `cy` each start
/// a session; `ana` sends `bo` two messages, and he pulls, which opens a turn that fetches both. He
/// sends to `agent/cy`; runs the next action the refusal offers, as a shell reads it; sends again
/// with `--parent` and the second task; and then about the first task, with that parent and
/// `--joins`.
///
/// Expected behavior:
/// - the pull shows both tasks;
/// - the first send is refused `parent_unnamed`, and offers one next action, `munus send --help`;
/// - what that shows holds the option `parent`;
/// - the send that names its parent opens a task;
/// - the one with `--joins` is refused `invalid_usage`.
#[test]
fn a_session_refused_parent_unnamed_finds_the_option_that_names_one_and_its_send_lands() {
    let place = Place::made("parents");
    let (_running, _port) = seated(&place, &["ana", "bo", "cy"], served(&place));
    let tasks = ["first", "second"]
        .map(|text| opened(&ran(&place, "ana", &["send", "agent/bo", "--text", text])));
    let pulled = ran(&place, "bo", &["pull"]);
    let send = ["send", "agent/cy", "--text", "status"];

    let refused = ran(&place, "bo", &send);
    let help = next(&refused);
    let shown = ran(&place, "bo", &help);
    let named = ran(
        &place,
        "bo",
        &[&send[..], &["--parent", &tasks[1]]].concat(),
    );
    let joining = ["--about", &tasks[0], "--joins", "--parent", &tasks[1]];
    let joined = ran(&place, "bo", &[&send[..], &joining].concat());

    let fetched: Vec<&Value> = (pulled["result"]["pull"]["shown"].as_array().into_iter())
        .flatten()
        .map(|shown| &shown["task"])
        .collect();
    assert_eq!(fetched, [&tasks[0], &tasks[1]], "{pulled}");
    assert_eq!(refused["error"]["reason"], "parent_unnamed", "{refused}");
    assert_eq!(help, ["send", "--help"]);
    let options = shown["result"]["leaf"]["arguments"].as_array();
    assert!(
        options.is_some_and(|all| all.iter().any(|option| option["name"] == "parent")),
        "{shown}"
    );
    assert_eq!(named["ok"], true, "{named}");
    assert!(opened(&named).starts_with("task-"), "{named}");
    assert_eq!(joined["error"]["reason"], "invalid_usage", "{joined}");
}
