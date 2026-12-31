// SPDX-License-Identifier: Apache-2.0
//! What a pull leads to: whatever it shows, last to the read of the seat's news, since no answer of
//! it says whether news waits; with no call made to know. A pull that is refused keeps the next
//! action of its refusal.

use serde_json::{Value, json};

use super::super::acts::scripted::{Scripted, Step};
use super::super::{Failed, Place, answered};
use super::{at, heard, once, pulled, seat, tree_of};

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

/// Every answer of a pull leads to the seat's news, and to nothing else.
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
