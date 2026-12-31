// SPDX-License-Identifier: Apache-2.0
//! The cursor for a task, over HTTP: it counts for the task it names alone, until that task's
//! custody ends, and passes no news; and a task it never names is shown again until its deadline.

use serde_json::{Value, json};

use super::super::live::START;
use super::{Agents, unmarked};

/// How long a task has to its deadline where its sender states none: fourteen days, in seconds.
const FORTNIGHT: u64 = 14 * 24 * 60 * 60;

/// A task closed by attention, as [`Agents::stands`](super::Agents::stands) gives it.
fn attended() -> (Value, Value) {
    (json!("closed"), json!("attention"))
}

/// A task its runtime holds and has not finished, as [`Agents::stands`](super::Agents::stands)
/// gives it.
fn held() -> (Value, Value) {
    (json!("taken"), Value::Null)
}

/// Of two tasks one turn fetched, only the one reported as shown completes when the turn ends.
///
/// Scenario: ana asks bo two things; he takes both, pulls both into the turn `u1`, and his runtime
/// reports the second shown, then reports it again; then the turn ends (§4.5, §7).
///
/// Expected behavior:
/// - each report is answered with the task and the place, `0`, since no news was reported there;
/// - the second task is closed, completed by attention; the first, though earlier on his head, is
///   still his, and not finished.
#[test]
fn of_two_tasks_a_turn_fetched_only_the_one_reported_completes() {
    let agents = Agents::new("news-two", &["ana", "bo"]);
    let first = agents.sends("ana", "bo", "one");
    let second = agents.sends("ana", "bo", "two");
    agents.takes("bo", &[&first, &second]);
    agents.pulls("bo", "u1", &[&first, &second]);

    let reported = [agents.shows("bo", &second), agents.shows("bo", &second)];
    agents.does("bo", "attend", &json!(["u1"]), None);

    let kept = (200, json!({"cursor": {"kept": "0", "task": second}}));
    assert_eq!(reported, [kept.clone(), kept]);
    assert_eq!(agents.stands("bo", &first), held());
    assert_eq!(agents.stands("bo", &second), attended());
}

/// A task a turn fetched and its runtime never reports is shown again at each later pull that names
/// it, turn after turn, for as long as each turn is ended; its deadline ends it, its sender is
/// told, and what it asked is still read.
///
/// Scenario: ana asks bo something, stating no deadline, and he takes it. In each of five turns,
/// two more than the line of three that sets a task aside, she asks him one thing more, which he
/// takes; he pulls both, reports the later one alone, and ends the turn. The held clock is moved to
/// a second before the first's deadline, fourteen days after it was sent, then to it; then ana and
/// bo read its message (§4.2, §4.5).
///
/// Expected behavior:
/// - each pull shows both; after each turn the first is still his, not finished, and the later one
///   is closed, completed by attention;
/// - a second before its deadline the first is still his, and at it the first is closed;
/// - ana's news holds the ending of each later task, completed, and then the first's, expired, with
///   its message, and nothing that says it was set aside;
/// - each of the two reads the message with what ana asked.
#[test]
fn a_task_never_reported_is_shown_turn_after_turn_until_its_deadline_ends_it() {
    let agents = Agents::new("news-unreported", &["ana", "bo"]);
    let first = agents.sends("ana", "bo", "status?");
    agents.takes("bo", &[&first]);

    let mut told = Vec::new();
    for turn in ["u1", "u2", "u3", "u4", "u5"] {
        let later = agents.sends("ana", "bo", turn);
        agents.takes("bo", &[&later]);
        agents.pulls("bo", turn, &[&first, &later]);
        let _reported = agents.shows("bo", &later);
        agents.does("bo", "attend", &json!([turn]), None);

        assert_eq!(agents.stands("bo", &first), held(), "{turn}");
        assert_eq!(agents.stands("bo", &later), attended(), "{turn}");
        told.push((json!("completed"), json!(later)));
    }
    agents.moves_clock(START + FORTNIGHT - 1);
    let before = agents.stands("ana", &first);
    agents.moves_clock(START + FORTNIGHT);
    let news = unmarked(&agents.news("ana"));
    let read = ["ana", "bo"].map(|who| {
        let message =
            json!({"as": {"seat": format!("agent/{who}")}, "of": {"message": "message-1"}});
        let (status, seen) = agents.asked(who, "reads", &message);
        (status, seen["message"]["text"].clone())
    });

    assert_eq!(before, held());
    assert_eq!(agents.stands("ana", &first), (json!("closed"), Value::Null));
    told.push((json!("expired"), json!(first)));
    let said: Vec<_> = (news.iter())
        .map(|item| (item["ending"].clone(), item["fact"].clone()))
        .collect();
    assert_eq!(said, told);
    assert_eq!(
        news.last(),
        Some(&json!({
            "word": "ending", "fact": first, "from": "agent/ana", "to": "agent/bo",
            "ending": "expired", "message": "message-1",
        }))
    );
    assert_eq!(read, [(200, json!("status?")), (200, json!("status?"))]);
}

/// An answer that came while nobody attended the seat is still news once the agent is back,
/// whatever work it has taken and reported since.
///
/// Scenario: ana asks bo something and ends her registration; bo answers her. She registers again,
/// is sent something by bo, takes it, pulls it, reports it shown and ends the turn. Then she reports
/// her news shown, and one more task of bo's, which she takes and pulls into a second turn.
///
/// Expected behavior:
/// - the new task's report is answered the place `0`: it passes no news;
/// - the task completes, and ana's news still holds the message that joined and her task's ending;
/// - once she reports the last of the two shown, nothing is left;
/// - the report of the task after that is answered the place her news was reported to, `2`.
#[test]
fn an_answer_that_came_to_an_empty_seat_is_still_news_after_new_work_was_reported() {
    let agents = Agents::new("news-empty", &["bo"]);
    let begun = agents.does("ana", "take", &json!(["agent/ana"]), None);
    let asked = agents.sends("ana", "bo", "status?");
    let hold = &begun["opened"][0]["fact"];
    agents.does("ana", "release", &json!([["hold", hold]]), None);
    agents.takes("bo", &[&asked]);
    agents.does("bo", "answer", &json!([["task", asked]]), Some("green"));
    agents.does("ana", "take", &json!(["agent/ana"]), None);
    let work = agents.sends("bo", "ana", "a quote?");
    agents.takes("ana", &[&work]);
    agents.pulls("ana", "u1", &[&work]);

    let reported = agents.shows("ana", &work);
    agents.does("ana", "attend", &json!(["u1"]), None);
    let news = agents.news("ana");
    let last = news.last().unwrap()["mark"].as_str().unwrap().to_owned();
    let (status, shown) = agents.shows_news("ana", "ana", &last);
    let more = agents.sends("bo", "ana", "and by when?");
    agents.takes("ana", &[&more]);
    agents.pulls("ana", "u2", &[&more]);
    let placed = agents.shows("ana", &more);

    assert_eq!(
        reported,
        (200, json!({"cursor": {"kept": "0", "task": work}}))
    );
    assert_eq!(agents.stands("ana", &work), attended());
    let said: Vec<_> = (news.iter())
        .map(|item| (item["word"].clone(), item["fact"].clone()))
        .collect();
    assert_eq!(
        said,
        [
            (json!("joined"), json!("message-2")),
            (json!("ending"), json!(asked))
        ]
    );
    assert_eq!((status, &shown["news"]["kept"]), (200, &json!("2")));
    assert_eq!(
        placed,
        (200, json!({"cursor": {"kept": "2", "task": more}}))
    );
    assert_eq!(agents.news("ana"), Vec::<Value>::new());
}

/// A task given back and taken again starts as not shown: a turn that fetches it completes it only
/// once it is reported again.
///
/// Scenario: ana asks bo something; he takes it, pulls it into `u1`, reports it shown, and gives it
/// back before the turn ends. His runtime reports it once more, holding it no longer. He takes it
/// again, pulls it into `u2`, and ends that turn with no report; then pulls it into `u3`, reports
/// it, and ends that turn (§4.5).
///
/// Expected behavior:
/// - the report he makes while he does not hold it is answered `{"cursor":{}}`;
/// - after `u2` it is still his, not finished; after `u3` it is closed, completed by attention.
#[test]
fn a_task_given_back_and_taken_again_starts_as_not_shown() {
    let agents = Agents::new("news-again", &["ana", "bo"]);
    let task = agents.sends("ana", "bo", "status?");
    agents.takes("bo", &[&task]);
    agents.pulls("bo", "u1", &[&task]);
    let _reported = agents.shows("bo", &task);
    agents.does("bo", "release", &json!([["task", task]]), None);

    let let_go = agents.shows("bo", &task);
    agents.takes("bo", &[&task]);
    agents.pulls("bo", "u2", &[&task]);
    agents.does("bo", "attend", &json!(["u2"]), None);
    let unshown = agents.stands("bo", &task);
    agents.pulls("bo", "u3", &[&task]);
    let reported = agents.shows("bo", &task);
    agents.does("bo", "attend", &json!(["u3"]), None);

    assert_eq!(let_go, (200, json!({"cursor": {}})));
    assert_eq!(unshown, held());
    assert_eq!(
        reported,
        (200, json!({"cursor": {"kept": "0", "task": task}}))
    );
    assert_eq!(agents.stands("bo", &task), attended());
}
