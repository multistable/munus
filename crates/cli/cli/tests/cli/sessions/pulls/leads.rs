// SPDX-License-Identifier: Apache-2.0
//! What a pull leads to: whatever it shows, to the read of the seat's news, since no answer of it
//! says whether news waits; with no call made to know. But where the seat it read was `nothing` to
//! the session, and it shows nothing, to the start that takes the seat. A pull that is refused keeps
//! the next action of its refusal.

use serde_json::{Value, json};

use super::super::acts::scripted::{Scripted, Step};
use super::super::{Failed, Place, START, answered};
use super::{TURN, at, heard, once, pulled, seat, tree_of};

/// The one next action of a pull that was answered.
const NEWS: &str = "Read the seat's news: what came back to it, answers, questions and endings among it, and is not yet reported as shown; it may be empty, it is `nothing` where the session no longer holds its seat, and the read moves nothing";

/// A line of `munus pull`: its words, the server's steps, the calls that it makes, by their routes,
/// and what it leads to.
struct Pull<'line> {
    words: &'line [&'line str],
    steps: Vec<Step>,
    calls: &'line [&'line str],
    leads: &'line Value,
}

/// The answer of a read that shows its reader nothing.
fn nothing() -> Step {
    Step::Answer(200, json!({ "nothing": {} }).to_string())
}

/// Every answer of a pull that finds its seat, or that names its task, leads to the seat's news, and
/// to nothing else.
///
/// Scenario: a scripted server for each of `ana`'s lines: `munus pull` where `task-1` waits; where
/// nothing does; `munus pull task-1`; and `munus pull task-1` that the server refuses `not_held`
/// (§4.6).
///
/// Expected behavior:
/// - the first three print `munus read news` as their one next action, whose words say what it
///   gives, that it may be empty or `nothing`, and that it moves nothing;
/// - the last prints `munus pull --help`, as each refusal of no move of its own does;
/// - the server heard the calls of the pull and no other: a read, a take and a pull; a read; a
///   pull; a pull.
#[test]
fn every_answer_of_a_pull_leads_to_the_news() -> Result<(), Failed> {
    let shows = || Step::Answer(200, pulled(&["task-1"]).to_string());
    let not_held = wire::Refusal::not_held();
    let refused = serde_json::to_string(&wire::Problem::new(not_held, 409, None)?)?;
    let news = json!([{ "command": "munus read news", "description": NEWS }]);
    let help = json!([{ "command": "munus pull --help", "description": "Show the form and the options that `pull` takes" }]);
    let table = [
        Pull {
            words: &["pull"],
            steps: vec![seat(&["task-1"]), Step::Receipt, shows()],
            calls: &["reads", "acts", "signals"],
            leads: &news,
        },
        Pull {
            words: &["pull"],
            steps: vec![seat(&[])],
            calls: &["reads"],
            leads: &news,
        },
        Pull {
            words: &["pull", "task-1"],
            steps: vec![shows()],
            calls: &["signals"],
            leads: &news,
        },
        Pull {
            words: &["pull", "task-1"],
            steps: vec![Step::Answer(409, refused)],
            calls: &["signals"],
            leads: &help,
        },
    ];
    for pull in table {
        let place = Place::new("leads")?;
        let server = Scripted::start(pull.steps);
        let tree = tree_of(&place, &at(&place, server.address()), once())?;

        let line = answered(&tree, pull.words)?;

        assert_eq!(&line["next_actions"], pull.leads, "{line}");
        let routes: Vec<String> = (heard(&server, pull.calls.len())?.into_iter())
            .map(|(route, _)| route)
            .collect();
        assert_eq!(routes, pull.calls, "{line}");
        assert_eq!(server.rest().len(), 0, "{line}");
    }
    Ok(())
}

/// A pull whose own seat is `nothing` to the session, and which has no task to name, leads to the
/// start of a session, and to nothing else.
///
/// Scenario: a scripted server that answers the read of the seat `nothing`, as munus answers a
/// session that does not hold it; `munus pull` of a session that holds no task (§2, §4.6).
///
/// Expected behavior:
/// - the pull answers `ok`, with the name of the turn that the next pull opens and nothing shown;
/// - its one next action is `munus register --help`, whose words say that the session does not hold
///   its seat, and to start it again at its key and role;
/// - the server heard the read of the seat and no other call.
#[test]
fn a_pull_whose_seat_is_nothing_leads_to_a_start_alone() -> Result<(), Failed> {
    let place = Place::new("leads-nothing")?;
    let server = Scripted::start(vec![nothing()]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["ok"], true, "{line}");
    assert_eq!(
        line["result"],
        json!({ "pull": { "turn": TURN, "shown": [] } })
    );
    assert_eq!(
        line["next_actions"],
        json!([{ "command": "munus register --help", "description": START }])
    );
    let calls = heard(&server, 1)?;
    assert_eq!(
        (calls[0].0.as_str(), &calls[0].1["of"]),
        ("reads", &json!({ "seat": "agent/ana" }))
    );
    assert_eq!(server.rest().len(), 0, "{line}");
    Ok(())
}

/// A pull that names a task the session holds is decided by the server's answer to it, though the
/// seat it read was `nothing` to the session: no start is offered.
///
/// Scenario: a scripted server for each of two pulls of a session whose turn is open and names
/// `task-1`; each reads its seat as `nothing`; the first pull is refused `not_holder`, as munus
/// refuses a session that does not hold its seat, and the second shows `task-1`, as where the seat
/// was taken again between the read and the pull.
///
/// Expected behavior:
/// - the first is refused `not_holder`, and its one next action is `munus pull --help`, as each
///   refusal of no move of its own has;
/// - the second shows `task-1`, and its one next action is `munus read news`.
#[test]
fn a_pull_that_names_a_task_leads_by_its_own_answer() -> Result<(), Failed> {
    let refusal = wire::Problem::new(wire::Refusal::not_holder(), 409, None)?;
    let table = [
        (
            Step::Answer(409, serde_json::to_string(&refusal)?),
            json!([{ "command": "munus pull --help", "description": "Show the form and the options that `pull` takes" }]),
        ),
        (
            Step::Answer(200, pulled(&["task-1"]).to_string()),
            json!([{ "command": "munus read news", "description": NEWS }]),
        ),
    ];
    let mut came = Vec::new();
    for (step, leads) in table {
        let place = Place::new("leads-named")?;
        let server = Scripted::start(vec![nothing(), step]);
        let mut session = at(&place, server.address());
        (session.count, session.open) = (1, Some(TURN.to_owned()));
        session.named = vec!["task-1".to_owned()];
        let tree = tree_of(&place, &session, once())?;

        let line = answered(&tree, &["pull"])?;

        assert_eq!(line["next_actions"], leads, "{line}");
        came.push(line);
    }

    assert_eq!(came[0]["error"]["reason"], "not_holder", "{}", came[0]);
    assert_eq!(came[1]["result"], pulled(&["task-1"]), "{}", came[1]);
    Ok(())
}
