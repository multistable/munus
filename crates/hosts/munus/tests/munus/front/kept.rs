// SPDX-License-Identifier: Apache-2.0
//! The front's state file as the machine's other users and the front's next start meet it: its
//! owner's alone to read, however it was left; opened again whatever the agent answered; and rid of
//! what the agent said once munus has the task's end, or refused those words for good.

use std::time::Duration;

use serde_json::json;

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place, eventually};
use super::proxy::{Proxy, Switched};

/// The mode of the state file of the front in `place`.
#[cfg(unix)]
fn mode(place: &Place) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;
    let kept = std::fs::metadata(place.at("front.state")).unwrap();
    kept.permissions().mode() & 0o777
}

/// Leaves the file `name` of `place` open to every user to read, saying `text` where it says one.
#[cfg(unix)]
fn open_to_all(place: &Place, name: &str, text: Option<&str>) {
    use std::os::unix::fs::PermissionsExt as _;
    if let Some(text) = text {
        std::fs::write(place.at(name), text).unwrap();
    }
    std::fs::set_permissions(place.at(name), std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// The state file is its owner's alone to read from the moment it is made, and after each change,
/// since it may hold what an agent said to a sender.
///
/// Scenario: a front started with no state file; once it is ready, ana sends `now`, which the file
/// names while the agent has it.
///
/// Expected behavior:
/// - the file's mode is `0600` once the front is ready, and once the file changed.
#[cfg(unix)]
#[test]
fn the_state_file_is_its_owner_s_alone_to_read_at_every_change() {
    let place = Place::made("kept-private");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    let made = mode(&place);

    place.send("ana", "m1", &json!("now"), &[]);
    let changed = eventually(CARRIED, || place.kept().contains("agent-context"));
    let after = mode(&place);

    assert!(changed, "{} {}", place.kept(), front.written());
    assert_eq!([made, after], [0o600, 0o600], "{made:o} {after:o}");
}

/// A state file left open to every user is its owner's alone from the next change, and so is one
/// written where a draft was left as open.
///
/// Scenario: a state file and its draft, each `0644`, as an older front wrote them, and a front
/// started with that file; once it is ready, the file is left `0644` again, and ana sends `now`.
///
/// Expected behavior:
/// - the file's mode is `0600` once the front is ready, and no draft is left;
/// - it is `0600` again once the file changed.
#[cfg(unix)]
#[test]
fn a_state_file_left_open_is_closed_at_the_next_change() {
    let place = Place::made("kept-open");
    let agent = Agent::start(Ids::Forgotten);
    open_to_all(&place, "front.state", Some(r#"{"tasks":{},"threads":{}}"#));
    open_to_all(&place, "front.draft", Some("half"));
    let front = place.front(&agent, &[]);
    let ready = front.ready();
    let (started, draft) = (mode(&place), place.at("front.draft").exists());

    open_to_all(&place, "front.state", None);
    place.send("ana", "o1", &json!("now"), &[]);
    let changed = eventually(CARRIED, || place.kept().contains("agent-context"));
    let after = mode(&place);

    assert_eq!(ready["event"], "front.ready", "{ready}");
    assert!(changed && !draft, "{} {}", place.kept(), front.written());
    assert_eq!([started, after], [0o600, 0o600], "{started:o} {after:o}");
}

/// No answer of an agent's keeps the front from starting: one nested as deep as an answer is read is
/// kept in a file that the next start opens.
///
/// Scenario: behind a proxy that refuses the front's answers `not_holder`, as munus does on a task
/// another holds, ana sends `talk deep`, whose answer is nested to the deepest that JSON is read;
/// once the log says that munus no longer holds the task for the front, the front is killed, and
/// started again.
///
/// Expected behavior:
/// - the state file names the task after the kill;
/// - the next start is ready, and the task ends answered, as munus takes that answer;
/// - the agent was sent one message.
#[test]
fn an_answer_nested_as_deep_as_one_is_read_is_opened_at_the_next_start() {
    let place = Place::made("kept-deep");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let mut first = place.front_at(&agent, &[], proxy.port.to_string());
    first.ready();
    proxy.switch("answer", Some(Switched::Refused));
    let task = place.send("ana", "n1", &json!("talk deep"), &[]);
    let lost = format!("{task}: munus no longer holds it for this front");
    let stopped = eventually(CARRIED, || first.written().contains(&lost));
    first.killed();
    let kept = place.kept();

    let again = place.front(&agent, &[]);
    let ready = again.ready();
    let closed = place.reads("ana", &task, "closed");
    let ended = place.task("ana", &task);

    let written = again.written();
    assert!(
        stopped && kept.contains(&task),
        "{kept} {}",
        first.written()
    );
    assert_eq!(ready["event"], "front.ready", "{ready}");
    assert!(closed, "{ended} {written}");
    assert_eq!(ended["ending"], "completed", "{ended} {written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// What the agent said at once is kept no longer than the task is open at munus: whoever ends the
/// task, the front forgets it as it ends, while it goes on running.
///
/// Scenario: ana sends `talk`, whose answer munus refuses `not_holder`, as on a task another holds;
/// in another place she sends `refuse`, whose refusal munus refuses for good, so that the front
/// leaves the task to its deadline; each time the front's carry stops with what the agent said kept,
/// and then ana cancels the task.
///
/// Expected behavior:
/// - the state file holds what the agent said while the task is open;
/// - it holds neither that nor the task once ana canceled it, with no other message to the seat;
/// - the front still runs.
#[test]
fn what_the_agent_said_at_once_is_forgotten_once_the_task_ends_at_munus() {
    let cases = [
        ("talk", None, "said: talk", "no longer holds it"),
        (
            "refuse",
            Some("refuse"),
            "The agent refused",
            "did not take its refusal",
        ),
    ];
    for (says, unbuilt, words, stops) in cases {
        let place = Place::made(&format!("forgotten-{says}"));
        let agent = Agent::start(Ids::Forgotten);
        let port = place.running.address().port();
        let proxy = unbuilt.map_or_else(
            || Proxy::passing(port),
            |act| Proxy::not_building(port, act),
        );
        let mut front = place.front_at(&agent, &[], proxy.port.to_string());
        front.ready();
        proxy.switch("answer", Some(Switched::Refused));
        let task = place.send("ana", "f1", &json!(says), &[]);
        let stopped = eventually(CARRIED, || front.written().contains(stops));
        let kept = place.kept();

        place.acted("ana", ("cancel", "f2"), &json!(["task", task]));
        let forgotten = eventually(Duration::from_secs(5), || !place.kept().contains(&task));

        let (after, written) = (place.kept(), front.written());
        assert!(stopped && kept.contains(words), "{kept} {written}");
        assert!(forgotten && !after.contains(words), "{after} {written}");
        assert!(front.child.try_wait().unwrap().is_none(), "{written}");
    }
}

/// What the agent said at once outlives a wait for the task's end that runs out: the front waits
/// again, and what it kept is still the task's answer when the task comes back.
///
/// Scenario: ana sends `talk`, whose answer munus refuses `not_holder`, as on a task another holds;
/// the front's first wait for the task's end runs out, the task open still, answered `not_ended`;
/// once the front waits again, answers go through, and `bo` releases the task by hand, so that the
/// front takes it again.
///
/// Expected behavior:
/// - the front waits again for the task's end, and the state file still holds what the agent said;
/// - the task ends answered `said: talk`, and the agent was sent one message.
#[test]
fn what_the_agent_said_at_once_outlives_a_wait_for_the_end_that_runs_out() {
    let place = Place::made("kept-run-out");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    proxy.switch("answer", Some(Switched::Refused));
    proxy.switch("end", Some(Switched::RunOut));
    let task = place.send("ana", "w1", &json!("talk"), &[]);
    let again = eventually(CARRIED, || proxy.ids("end").len() == 2);
    let kept = place.kept();

    proxy.switch("answer", None);
    place.acted("bo", ("release", "w2"), &json!(["task", task]));
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(again, "{:?} {kept} {written}", proxy.ids("end"));
    assert!(kept.contains("said: talk"), "{kept} {written}");
    assert_eq!(answer, Some(json!("said: talk")), "{ended} {written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// A task that leaves the front more than once with what the agent said kept has one wait for its
/// end at munus, not one for each time it left.
///
/// Scenario: ana sends `talk`, whose answer munus refuses `not_holder`, as on a task another holds;
/// once the front waits for the task's end, `bo` releases the task by hand, so that the front takes
/// it again and loses it again, and once more; then ana cancels the task.
///
/// Expected behavior:
/// - the front lost the task three times, and forgot it as it ended;
/// - munus was asked for one wait for its end.
#[test]
fn a_task_lost_more_than_once_has_one_wait_for_its_end() {
    let place = Place::made("kept-one-wait");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    proxy.switch("answer", Some(Switched::Refused));
    let task = place.send("ana", "o1", &json!("talk"), &[]);
    let lost = format!("{task}: munus no longer holds it for this front");
    let times = || front.written().matches(&lost).count();
    let waits = eventually(CARRIED, || proxy.ids("end").len() == 1);

    for (id, lost) in [("o2", 2), ("o3", 3)] {
        place.acted("bo", ("release", id), &json!(["task", task]));
        eventually(CARRIED, || times() == lost);
    }
    place.acted("ana", ("cancel", "o4"), &json!(["task", task]));
    let forgotten = eventually(CARRIED, || !place.kept().contains(&task));

    let written = front.written();
    assert!(waits && times() == 3, "{} {written}", times());
    assert!(forgotten, "{} {written}", place.kept());
    assert_eq!(proxy.ids("end"), [task], "{written}");
}

/// What the agent said at once and munus refused for good leaves the state file before the front
/// goes on, and the task stays named there, so that the agent is never sent it again.
///
/// Scenario: ana sends `talk`, whose answer munus refuses for good, and the proxy holds the front's
/// next act, the words that say so; in another place she sends `refuse`, whose words munus refuses
/// for good, and the proxy holds the next act, the refusal.
///
/// Expected behavior:
/// - while that act is held, the state file names the task and not what the agent said;
/// - once it goes through, the task ends refused `failed`, and the agent was sent one message.
#[test]
fn what_the_agent_said_and_munus_refused_for_good_leaves_the_state_file() {
    let cases = [
        ("talk", "answer", "said: talk", "send"),
        ("refuse", "send", "The agent refused", "refuse"),
    ];
    for (says, refused, words, next) in cases {
        let place = Place::made(&format!("dropped-{says}"));
        let agent = Agent::start(Ids::Forgotten);
        let proxy = Proxy::not_building(place.running.address().port(), refused);
        let front = place.front_at(&agent, &[], proxy.port.to_string());
        front.ready();
        proxy.switch(next, Some(Switched::Held));
        let task = place.send("ana", "d1", &json!(says), &[]);
        let held = eventually(CARRIED, || proxy.ids(next).len() == 1);
        let kept = place.kept();

        proxy.switch(next, None);
        let (how, _, _) = place.refused("ana", &task);

        let written = front.written();
        assert!(held && kept.contains(&task), "{kept} {written}");
        assert!(!kept.contains(words), "{kept} {written}");
        assert_eq!(how, "refused failed", "{written}");
        assert_eq!(agent.sends().len(), 1, "{written}");
    }
}
