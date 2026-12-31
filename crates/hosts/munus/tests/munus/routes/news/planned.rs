// SPDX-License-Identifier: Apache-2.0
//! The end of a plan, over HTTP, as its author's news says it: a plan is no task, so the item is
//! its word, its fact and its mark alone, and a cursor for what came back passes it by that mark as
//! it passes any.

use serde_json::{Value, json};

use super::super::live::START;
use super::{Agents, unmarked};

/// Has ana plan a send of `text` to each of `to`, stating `stated` beside it, and returns the gated
/// act the plan waits as and the plan's digest.
fn plans(agents: &Agents, text: &str, to: &[&str], stated: &[Value]) -> (Value, Value) {
    let mut declared = vec![json!(to)];
    declared.extend_from_slice(stated);
    declared.push(json!(["plan", true]));
    let made = agents.does("ana", "send", &json!(declared), Some(text));
    (
        made["opened"][0]["fact"].clone(),
        made["plan"]["digest"].clone(),
    )
}

/// The end of a plan that did not pass is news to its author, its word, its fact and its mark
/// alone, until she reports that mark; a plan that passed tells her nothing.
///
/// Scenario: ana makes three plans. She applies the first, to bo, which passes; the second, to bo
/// and to a seat of a role nobody declared, whose apply ends it, `undeclared`; and leaves the
/// third, to bo, until the time she stated it expires at, the held clock moved there. She reads her
/// news after each. Then she reports the second's mark, and the third's, reading her news after
/// each (§4.6, §5).
///
/// Expected behavior:
/// - after the first her apply's receipt names the task it opened, and her news is `[]`;
/// - after the second, whose apply says that it ended that plan `undeclared`, it holds an `ending`
///   of that plan, and after the third one of the third too, each with a `mark` and no other field;
/// - the first report leaves the third's end alone, its mark as it was, and the next leaves none.
#[test]
fn a_plan_s_end_is_news_to_its_author_as_its_word_fact_and_mark_alone() {
    let agents = Agents::new("news-planned", &["ana", "bo"]);
    let due = START + 60;
    let applies = |plan: &Value| agents.does("ana", "apply", &json!([["plan", plan]]), None);

    let (_, digest) = plans(&agents, "one?", &["agent/bo"], &[]);
    let passed = applies(&digest);
    let after_pass = agents.news("ana");
    let (failed, digest) = plans(&agents, "two?", &["agent/bo", "agnet/cara"], &[]);
    let ended = applies(&digest);
    let after_failure = agents.news("ana");
    let expires = json!(["expires", due.to_string()]);
    let (left, _) = plans(&agents, "three?", &["agent/bo"], &[expires]);
    agents.moves_clock(due);
    let after_expiry = agents.news("ana");
    let marks = agents.marks("ana");
    let reported: Vec<_> = (marks.iter())
        .map(|mark| {
            let (status, _) = agents.shows_news("ana", "ana", mark);
            (status, agents.news("ana"))
        })
        .collect();

    let ending = |plan: &Value| json!({"word": "ending", "fact": plan});
    assert_eq!(passed["opened"][0]["kind"], json!("task"), "{passed}");
    assert_eq!(after_pass, Vec::<Value>::new());
    let how = [&ended["ended"]["gated"], &ended["ended"]["ending"]];
    assert_eq!(how, [&failed, &json!("undeclared")], "{ended}");
    assert_eq!(unmarked(&after_failure), [ending(&failed)]);
    assert_eq!(unmarked(&after_expiry), [ending(&failed), ending(&left)]);
    assert_eq!(
        reported,
        [(200, after_expiry[1..].to_vec()), (200, Vec::new())]
    );
}
