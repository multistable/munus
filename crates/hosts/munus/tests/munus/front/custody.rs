// SPDX-License-Identifier: Apache-2.0
//! The agent is asked for a piece of work once: whatever munus refuses or fails of the front's
//! words, and whoever takes the task from the front at munus, no message reaches the agent twice.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place, eventually, on_both};
use super::proxy::{Proxy, STOP, Switched};

/// Words munus refuses cost a task those words alone: past its limit of messages the front still
/// ends each task the agent failed, without the agent's word, and has no work done again.
///
/// Scenario: `--at-once 1`; ana and cy send six tasks each that the agent fails with words at
/// once, so that the front owes twelve messages within the minute in which munus takes ten.
///
/// Expected behavior:
/// - each task ends refused `failed`;
/// - ten have the agent's word, and two have none;
/// - the agent was sent twelve messages, one for each.
#[test]
fn a_word_munus_refuses_is_dropped_and_its_task_ended_without_it() {
    let place = Place::made("burst");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &["--at-once", "1"]);
    front.ready();

    let sent: Vec<(&str, String)> = (0..12)
        .map(|number| {
            let who = if number % 2 == 0 { "ana" } else { "cy" };
            let says = json!(format!("break {number}"));
            (who, place.send(who, &format!("a{number}"), &says, &[]))
        })
        .collect();
    let ended: Vec<(String, Value)> = (sent.iter())
        .map(|(who, task)| {
            let (how, words, _) = place.refused(who, task);
            (how, words)
        })
        .collect();

    let written = front.written();
    assert!(
        ended.iter().all(|(how, _)| how == "refused failed"),
        "{ended:?} {written}"
    );
    let worded = ended.iter().filter(|(_, words)| words == "it broke");
    assert_eq!(worded.count(), 10, "{ended:?} {written}");
    assert_eq!(ended.iter().filter(|(_, words)| words.is_null()).count(), 2);
    assert_eq!(agent.sends().len(), 12, "{written}");
}

/// An act munus fails at is made again, the same act, until munus takes it: an agent that has
/// answered, or failed, is not asked again for what munus could not keep.
///
/// Scenario: for munus's `answer` and its `refuse`, each behind a proxy that answers the front's
/// first such act 500, `internal_error`: ana sends `purge`, which the agent answers at once, or
/// `break`, which it fails at once.
///
/// Expected behavior:
/// - the task ends answered, or refused `failed`;
/// - the front made the act twice, under one id; the agent was sent one message.
#[test]
fn an_act_munus_fails_at_is_made_again_under_its_id() {
    std::thread::scope(|scope| {
        for (act, text, comes) in [
            ("answer", "purge", "completed answer"),
            ("refuse", "break", "refused failed"),
        ] {
            scope.spawn(move || {
                let place = Place::made(&format!("failing-{act}"));
                let agent = Agent::start(Ids::Forgotten);
                let proxy = Proxy::failing_at(place.running.address().port(), act);
                let front = place.front_at(&agent, &[], proxy.port.to_string());
                front.ready();

                let task = place.send("ana", "b1", &json!(text), &[]);
                let (how, _, _) = place.refused("ana", &task);

                assert_eq!(how, comes, "{}", front.written());
                let ids = proxy.ids(act);
                assert!(
                    matches!(ids.as_slice(), [first, second] if first == second),
                    "{ids:?}"
                );
                assert_eq!(agent.sends().len(), 1);
            });
        }
    });
}

/// An act munus has not built is refused for good, whatever its status: it is made once, and the
/// task ends without it, since no wait changes that answer.
///
/// Scenario: over each binding, behind a proxy that answers the front's `answer` 501, `not_built`,
/// ana sends `purge`, which the agent answers at once; then, behind one that answers its `send` so,
/// ana sends `ask`, whose question is a message.
///
/// Expected behavior:
/// - the first ends refused `failed`, its last word naming `not_built` and what munus stopped at,
///   the act made once;
/// - the second ends refused `failed` with no word, its question and its last word each made once;
/// - the agent was sent one message for each, and the log names what munus stopped at, and never
///   that munus is out of reach.
#[test]
fn an_act_munus_has_not_built_is_made_once_and_the_task_ends() {
    for (act, text, made, worded) in [("answer", "purge", 1, true), ("send", "ask", 2, false)] {
        on_both(&format!("unbuilt-{act}"), |place, agent| {
            let proxy = Proxy::not_building(place.running.address().port(), act);
            let front = place.front_at(agent, &[], proxy.port.to_string());
            front.ready();

            let task = place.send("ana", "h1", &json!(text), &[]);
            let (how, words, _) = place.refused("ana", &task);

            let written = front.written();
            let stop = format!("not_built: {STOP}");
            assert_eq!(how, "refused failed", "{written}");
            let named = words.as_str().is_some_and(|words| words.contains(&stop));
            assert_eq!(named, worded, "{words}");
            let mut ids = proxy.ids(act);
            ids.dedup();
            assert_eq!((ids.len(), proxy.ids(act).len()), (made, made), "{written}");
            assert_eq!(agent.sends().len(), 1);
            assert!(written.contains(&stop), "{written}");
            assert!(!written.contains("out of reach"), "{written}");
        });
    }
}

/// A refusal munus has not built leaves the task to its deadline: nothing the front says ends it,
/// and the front neither tries again nor holds a place for it, nor asks the agent again later.
///
/// Scenario: over each binding, `--at-once 1`, behind a proxy that answers the front's `refuse` 501,
/// `not_built`: ana sends `break`, which the agent fails at once, then cy `purge`; the front is
/// stopped, and started again with munus itself before it.
///
/// Expected behavior:
/// - cy's task ends answered; ana's is open still, the act made once, the log naming what munus
///   stopped at;
/// - the next start ends ana's refused `failed`, the agent sent one message for each.
#[test]
fn a_refusal_munus_has_not_built_leaves_the_task_to_its_deadline() {
    on_both("unbuilt-refuse", |place, agent| {
        let proxy = Proxy::not_building(place.running.address().port(), "refuse");
        let mut front = place.front_at(agent, &["--at-once", "1"], proxy.port.to_string());
        front.ready();

        let left = place.send("ana", "i1", &json!("break"), &[]);
        let next = place.send("cy", "i2", &json!("purge"), &[]);
        let (_, answer) = place.ended("cy", &next);
        let position = place.task("ana", &left)["position"].clone();
        let written = front.stopped();
        let again = place.front(agent, &[]);
        again.ready();
        let (how, _, _) = place.refused("ana", &left);

        assert_eq!(answer, Some(json!("done: purge")), "{written}");
        assert_ne!(position, "closed", "{written}");
        assert_eq!(proxy.ids("refuse").len(), 1, "{written}");
        assert!(
            written.contains(&format!(
                "{left}: munus did not take its refusal: not_built: {STOP}"
            )),
            "{written}"
        );
        assert_eq!(how, "refused failed", "{}", again.written());
        assert_eq!(agent.sends().len(), 2, "{}", again.written());
    });
}

/// A message the agent refused for good, whose refusal munus did not take, is not sent again: the
/// task stays in the state file, and the next start makes its refusal again, asking the agent
/// nothing.
///
/// Scenario: over each binding, behind a proxy that answers the front's `refuse` 501, `not_built`:
/// ana sends `refuse`, which the agent refuses for good; once the log says that munus did not take
/// the front's refusal, the front is stopped, and started again with munus itself before it.
///
/// Expected behavior:
/// - the next start ends the task refused `failed`, its last word the first start's, which names
///   the agent's refusal;
/// - the agent was sent one message;
/// - between the two starts the task was open at munus, and the state file named it.
#[test]
fn a_message_the_agent_refused_is_not_sent_again_where_munus_took_no_refusal() {
    on_both("refused-left", |place, agent| {
        let proxy = Proxy::not_building(place.running.address().port(), "refuse");
        let mut front = place.front_at(agent, &[], proxy.port.to_string());
        front.ready();

        let task = place.send("ana", "k1", &json!("refuse"), &[]);
        let untaken = format!("{task}: munus did not take its refusal");
        let left = eventually(CARRIED, || front.written().contains(&untaken));
        let written = front.stopped();
        let position = place.task("ana", &task)["position"].clone();
        let kept = place.kept();
        let again = place.front(agent, &[]);
        again.ready();
        let (how, words, _) = place.refused("ana", &task);

        let after = again.written();
        assert!(left, "{written}");
        assert_eq!(how, "refused failed", "{after}");
        let named = (words.as_str()).is_some_and(|words| words.starts_with("The agent refused"));
        assert!(named, "{words}");
        assert_eq!(agent.sends().len(), 1, "{written} {after}");
        assert_ne!(position, "closed", "{written}");
        assert!(kept.contains(&task), "{kept} {written}");
    });
}

/// A task released at munus under the front, by a person or at the end of its hold, waits there
/// again: the front that carries it takes it again and goes on with the task it has at the agent,
/// at work, with its question open, or still to say anything of it.
///
/// Scenario: ana sends `slow`, `talk late`, whose one answer comes once the agent is told to finish,
/// and `ask`; once the agent was sent the three and its question reached her, `bo` releases each at
/// the seat by hand; ana replies `warm` to the question, until when that task waits for her and for
/// no holder; once the front has taken each again, the agent is told to finish.
///
/// Expected behavior:
/// - the tasks end answered `done: slow`, `said: talk late` and `done: ask warm`;
/// - the agent was sent each of ana's four messages once, and the question reached her once.
#[test]
fn a_task_released_under_the_front_goes_on_with_the_same_task_at_the_agent() {
    let place = Place::made("released");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let cases = [
        ("slow", "done: slow", 1),
        ("talk late", "said: talk late", 1),
        ("ask", "done: ask warm", 3),
    ];
    let tasks = cases.map(|(text, _, _)| place.send("ana", text, &json!(text), &[]));
    let came = place.reads("ana", &tasks[2], "input_required")
        && eventually(CARRIED, || agent.sends().len() == 3);

    for task in &tasks {
        let id = format!("release-{task}");
        place.acted("bo", ("release", &id), &json!(["task", task]));
    }
    let about = [json!(["about", ["task", tasks[2]]])];
    place.send("ana", "warm", &json!("warm"), &about);
    let again = eventually(CARRIED, || {
        let takes = proxy.ids("take");
        (tasks.iter()).all(|task| {
            let of = format!("front-{task}-take-");
            takes.iter().filter(|id| id.starts_with(&of)).count() >= 2
        })
    });
    agent.finish();

    for ((text, answers, joins), task) in cases.iter().zip(&tasks) {
        let (ended, answer) = place.ended("ana", task);
        let written = front.written();
        assert_eq!(answer, Some(json!(answers)), "{text}: {ended} {written}");
        let joined = ended["joined_messages"].as_array().unwrap().len();
        assert_eq!(joined, *joins, "{text}: {ended} {written}");
    }
    assert!(came && again, "{}", front.written());
    assert_eq!(agent.sends().len(), 4, "{}", front.written());
}

/// A task taken again at the seat as its carry stops, as one munus no longer holds for the front, is
/// carried, whichever of the take and the carry's end comes first: it goes on with the same task at
/// the agent, and is not left with nobody on it until the next start.
///
/// Scenario: in each order, ana sends `slow`; once it reads `working`, munus is switched to refuse
/// the front's takes and to hold its turns' ends, and `bo` releases the task by hand, so that its
/// carry, which cannot take it again, stops and waits for its turn's end; once the log says so, the
/// agent is told to finish. Then either takes go through again, and once the front has taken the
/// task, its stopped carry's turn ends; or the front's next take is held, the turn ends, and half a
/// second later the take goes through.
///
/// Expected behavior:
/// - in each order, the task ends answered `done: slow`;
/// - the agent was sent one message.
#[test]
fn a_task_taken_again_as_its_carry_stops_is_carried() {
    std::thread::scope(|scope| {
        for (order, take) in [("take-first", None), ("end-first", Some(Switched::Held))] {
            scope.spawn(move || {
                let place = Place::made(&format!("retaken-{order}"));
                let agent = Agent::start(Ids::Forgotten);
                let proxy = Proxy::passing(place.running.address().port());
                let front = place.front_at(&agent, &[], proxy.port.to_string());
                front.ready();
                let task = place.send("ana", "l1", &json!("slow"), &[]);
                let working = place.reads("ana", &task, "working");

                proxy.switch("take", Some(Switched::Refused));
                proxy.switch("attend", Some(Switched::Held));
                place.acted("bo", ("release", "l2"), &json!(["task", task]));
                let lost = format!("{task}: munus no longer holds it for this front");
                let stopped = eventually(CARRIED, || front.written().contains(&lost));
                agent.finish();
                proxy.switch("take", take);
                let before = proxy.ids("take").len();
                let taken = eventually(CARRIED, || proxy.ids("take").len() > before);
                proxy.switch("attend", None);
                if take.is_some() {
                    let _ended = eventually(Duration::from_millis(500), || false);
                    proxy.switch("take", None);
                }
                let (ended, answer) = place.ended("ana", &task);

                let written = front.written();
                assert!(working && stopped && taken, "{order}: {written}");
                let done = Some(json!("done: slow"));
                assert_eq!(answer, done, "{order}: {ended} {written}");
                assert_eq!(agent.sends().len(), 1, "{order}: {written}");
            });
        }
    });
}

/// A task released at munus as the front reports it is reported again once it is taken again,
/// before the front waits on it: no wait is held on a task that only the front's report would move.
///
/// Scenario: ana sends `slow`; munus's answer to the front's first report is held until `bo` has
/// released the task by hand.
///
/// Expected behavior:
/// - the front reports the task a second time, and it reads `working`;
/// - no wait of the front's on the task named it `taken`;
/// - the agent was sent one message.
#[test]
fn a_task_released_as_it_is_reported_is_reported_again_before_any_wait() {
    let place = Place::made("released-reported");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::answering_late(place.running.address().port(), "report");
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let task = place.send("ana", "d1", &json!("slow"), &[]);
    let held = eventually(CARRIED, || proxy.withheld.load(Ordering::SeqCst));

    place.acted("bo", ("release", "d2"), &json!(["task", task]));
    proxy.back();
    let reported = eventually(CARRIED, || proxy.ids("report").len() == 2);
    let working = place.reads("ana", &task, "working");

    let written = front.written();
    assert!(held && reported && working, "{written}");
    let waits = proxy.ids("wait");
    assert!(
        !waits.iter().any(|named| named == "taken"),
        "{waits:?} {written}"
    );
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// A state file that can no longer be written costs nothing while the front runs: what it would
/// hold stands for that start, and the log says that the file could not be written.
///
/// Scenario: `--state` in a folder of its own, removed once the front is ready; ana sends `now`,
/// and once it is answered, `now` again in the conversation the first began.
///
/// Expected behavior:
/// - each ends answered `done: now`, and the agent holds two tasks in one context, which only the
///   state keeps from the first to the second;
/// - the log says that the state file could not be written.
#[test]
fn a_state_file_that_can_no_longer_be_written_costs_nothing_while_the_front_runs() {
    let place = Place::made("unwritten");
    let agent = Agent::start(Ids::Forgotten);
    std::fs::create_dir(place.at("kept")).unwrap();
    let front = place.front_keeping(&agent, "kept/front.state");
    front.ready();
    std::fs::remove_dir_all(place.at("kept")).unwrap();

    let first = place.send("ana", "j1", &json!("now"), &[]);
    let (began, one) = place.ended("ana", &first);
    let goes_on = [json!(["about", ["message", began["message"]]])];
    let second = place.send("ana", "j2", &json!("now"), &goes_on);
    let (_, two) = place.ended("ana", &second);

    let written = front.written();
    let answer = Some(json!("done: now"));
    assert_eq!((&one, &two), (&answer, &answer), "{written}");
    assert_eq!((agent.tasks(), agent.contexts().len()), (2, 1), "{written}");
    assert!(written.contains("could not be written"), "{written}");
}

/// A task released at munus while no front ran is gone on with by the next start, which has the
/// agent's task in its state file.
///
/// Scenario: ana sends `slow`; once it reads `working`, the front is killed; `bo` releases the task
/// by hand, so that it waits; the front starts again; the agent is told to finish.
///
/// Expected behavior:
/// - the task read `waiting` between the two;
/// - it ends answered `done: slow`; the agent was sent one message.
#[test]
fn a_task_released_between_two_starts_is_not_sent_again() {
    let place = Place::made("released-between");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "d1", &json!("slow"), &[]);
    let working = place.reads("ana", &task, "working");

    front.killed();
    place.acted("bo", ("release", "d2"), &json!(["task", task]));
    let waiting = place.reads("ana", &task, "waiting");
    let front = place.front(&agent, &[]);
    front.ready();
    agent.finish();
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(working && waiting, "{written}");
    assert_eq!(answer, Some(json!("done: slow")), "{ended} {written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// A task that waits at the seat and that munus lets the front not take makes it wait, not spin:
/// the seat's wait is answered at once for as long as the task is there.
///
/// Scenario: ana sends `bonjour`, munus behind a proxy that refuses each take of the front's; from
/// the first take on, a second and a half.
///
/// Expected behavior:
/// - the front asked at most three times, and at least twice.
#[test]
fn a_task_the_front_may_not_take_is_asked_for_a_second_apart() {
    let place = Place::made("untakeable");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::refusing_takes(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();

    place.send("ana", "e1", &json!("bonjour"), &[]);
    let first = eventually(CARRIED, || !proxy.ids("take").is_empty());
    let _passed = eventually(Duration::from_millis(1_500), || false);

    let asked = proxy.ids("take").len();
    assert!(first, "{}", front.written());
    assert!((2..=3).contains(&asked), "{asked} {}", front.written());
    assert_eq!(agent.sends().len(), 0);
}

/// A cancel reaches an agent whose reads fail: it is tried once, wherever the agent is, since
/// nothing else tells the agent to stop.
///
/// Scenario: ana sends `slow`; once it reads `working`, the agent answers each read of a task 503;
/// once it has answered one so, ana cancels the task.
///
/// Expected behavior:
/// - the agent is asked once to cancel its task.
#[test]
fn a_cancel_is_tried_once_at_an_agent_out_of_reach() {
    let place = Place::made("cancel-out-of-reach");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "f1", &json!("slow"), &[]);
    let working = place.reads("ana", &task, "working");

    agent.ails();
    let failed = eventually(CARRIED, || front.written().contains("503"));
    place.acted("ana", ("cancel", "f2"), &json!(["task", task]));
    let canceled = eventually(CARRIED, || !agent.called("CancelTask").is_empty());
    let _passed = eventually(Duration::from_millis(300), || false);

    let written = front.written();
    assert!(working && failed && canceled, "{written}");
    assert_eq!(agent.called("CancelTask").len(), 1, "{written}");
}

/// A front whose registration is released under it has no seat to attend, and ends, saying so once:
/// what it carried waits at munus for whoever takes the seat.
///
/// Scenario: ana sends `slow`; once it reads `working`, the registration the front's session is kept
/// under is released by hand; then the front starts again, and the agent is told to finish.
///
/// Expected behavior:
/// - the front exits with a class other than 0, its last line munus's refusal, `not_holder`, and
///   writes no `front.stopped`;
/// - the next start ends the task answered `done: slow`, the agent sent one message.
#[test]
fn a_front_whose_seat_is_no_longer_its_own_ends() {
    let place = Place::made("seat-gone");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "g1", &json!("slow"), &[]);
    let working = place.reads("ana", &task, "working");

    place.acted(
        "bo",
        ("release", "g2"),
        &json!(["hold", place.registration()]),
    );
    let status = front.exited(Duration::from_secs(10));
    let written = front.out.text();
    let again = place.front(&agent, &[]);
    again.ready();
    agent.finish();
    let (ended, answer) = place.ended("ana", &task);

    assert!(working, "{written}");
    let code = status.and_then(|status| status.code());
    assert!(code.is_some_and(|code| code != 0), "{code:?} {written}");
    let last: Value = serde_json::from_str(written.lines().last().unwrap()).unwrap();
    assert_eq!(last["error"]["reason"], "not_holder", "{written}");
    assert_eq!(written.matches("not_holder").count(), 1, "{written}");
    assert!(!written.contains("front.stopped"), "{written}");
    assert_eq!(
        answer,
        Some(json!("done: slow")),
        "{ended} {}",
        again.written()
    );
    assert_eq!(agent.sends().len(), 1, "{}", again.written());
}
