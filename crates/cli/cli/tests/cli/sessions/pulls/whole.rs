// SPDX-License-Identifier: Apache-2.0
//! A pull reads what waits at the seat whole: it asks for no page, so that no task past a page's
//! end is left out of it.

use serde_json::json;

use super::super::acts::scripted;
use super::super::{Failed, Place, answered};
use super::{at, heard, names, once, pulled, seat, tree_of};

/// A pull asks for no page of the seat, and takes and names each of the tasks it answers.
///
/// Scenario: the client's scripted server, which answers the read of the seat with 101 tasks
/// waiting, each take with its receipt and the pull with all shown; `munus pull`.
///
/// Expected behavior:
/// - the read holds what it is made as and what it reads, and no `first`;
/// - 101 takes follow, and the pull names the 101 tasks.
#[test]
fn a_pull_reads_the_seat_whole_and_takes_all_that_waits() -> Result<(), Failed> {
    let place = Place::new("pulls-whole")?;
    let tasks: Vec<String> = (1..=101).map(|nth| format!("task-{nth}")).collect();
    let tasks: Vec<&str> = tasks.iter().map(String::as_str).collect();
    let mut script = vec![seat(&tasks)];
    script.extend(tasks.iter().map(|_| scripted::Step::Receipt));
    script.push(scripted::Step::Answer(200, pulled(&tasks).to_string()));
    let server = scripted::Scripted::start(script);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["ok"], true, "{line}");
    let calls = heard(&server, 103)?;
    let read = json!({ "as": { "seat": "agent/ana" }, "of": { "seat": "agent/ana" } });
    assert_eq!(calls[0], ("reads".to_owned(), read));
    assert_eq!(names(&calls[102].1), json!(tasks));
    Ok(())
}
