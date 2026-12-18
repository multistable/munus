// SPDX-License-Identifier: Apache-2.0
//! What a carry comes to beyond the journey: two senders of one act id each answered their own, a
//! munus that goes away lived through, a take it never answered carried once, a report it refuses
//! gone on without, a position it names that the front does not know read a pause apart, an answer
//! or a refusal it did not take as the task left made when the task comes back, a refusal it never
//! answered found made, a question gone on with after its state file was lost, and a munus too old
//! for the front, which ends it.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place, eventually, on_both_keeping};
use super::proxy::{Proxy, STOP, Switched};

/// Two senders who use one act id are two messages to the agent, each its own answer, even at
/// an agent that keeps message ids: the id the agent is sent says whose act it is.
///
/// Scenario: an agent that keeps message ids; ana sends `bonjour` and cy sends `hola`, each under
/// the act id `same`.
///
/// Expected behavior:
/// - the agent opened two tasks;
/// - ana's task ends answered `done: bonjour`, cy's `done: hola`.
#[test]
fn two_senders_of_one_act_id_are_each_answered_their_own() {
    let place = Place::made("same-id");
    let agent = Agent::start(Ids::Kept);
    let front = place.front(&agent, &[]);
    front.ready();

    let ana = place.send("ana", "same", &json!("bonjour"), &[]);
    let cy = place.send("cy", "same", &json!("hola"), &[]);
    let (_, ana_answer) = place.ended("ana", &ana);
    let (_, cy_answer) = place.ended("cy", &cy);

    assert_eq!(agent.tasks(), 2, "{}", front.written());
    assert_eq!(ana_answer, Some(json!("done: bonjour")));
    assert_eq!(cy_answer, Some(json!("done: hola")));
}

/// A munus that goes away for longer than one call tries is lived through: the front keeps its
/// state, says once that munus is out of reach, tries again with a pause that has a ceiling, and
/// picks up its waits, on its seat and on the open question's task, where it left them.
///
/// Scenario: ana sends `ask`, and the agent's question reaches her; munus is killed, and started
/// again on its port and data 600 ms later, longer than a call of the front tries a refused
/// connection; then ana replies to the question and sends `now`, before either ends.
///
/// Expected behavior:
/// - the question's task ends answered `done: ask warm`, the new task `done: now`;
/// - the front said munus was out of reach exactly once, and is still running.
#[test]
fn a_munus_away_for_longer_than_a_call_tries_is_lived_through() {
    let mut place = Place::made("away");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let asked = place.send("ana", "w1", &json!("ask"), &[]);
    let question = eventually(CARRIED, || {
        place.task("ana", &asked)["position"] == "input_required"
    });

    place.restarted(Duration::from_millis(600));
    place.send(
        "ana",
        "w2",
        &json!("warm"),
        &[json!(["about", ["task", asked]])],
    );
    let fresh = place.send("ana", "w3", &json!("now"), &[]);
    let (_, replied) = place.ended("ana", &asked);
    let (_, answered) = place.ended("ana", &fresh);

    let written = front.written();
    assert!(question, "{written}");
    assert_eq!(replied, Some(json!("done: ask warm")), "{written}");
    assert_eq!(answered, Some(json!("done: now")), "{written}");
    assert_eq!(written.matches("out of reach").count(), 1, "{written}");
    assert!(front.child.try_wait().unwrap().is_none(), "{written}");
}

/// An end on what no wait mends gives back every task the front holds, those it sent on to the
/// agent among them, not only those it never sent.
///
/// Scenario: ana sends `slow`; once the front's state file names it, sent on, the agent starts
/// taking another credential than its file holds, so that its next read of the task is refused
/// twice.
///
/// Expected behavior:
/// - the front ends, its last line `agent_unfit` with `why` `credential`;
/// - ana's task is `waiting` again at munus.
#[test]
fn an_end_gives_back_a_task_it_sent_on() {
    let place = Place::made("ends-sent");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "e1", &json!("slow"), &[]);
    let sent = eventually(CARRIED, || {
        std::fs::read_to_string(place.at("front.state")).is_ok_and(|text| text.contains(&task))
    });

    agent.takes("another-secret");
    let ended = (front.out).until_quiet(|text| text.contains(r#""ok":false"#), CARRIED);
    let _status = front.exited(Duration::from_secs(5));
    let written = front.written();

    assert!(sent && ended, "{written}");
    let last: Value =
        serde_json::from_str(written.lines().rfind(|line| line.starts_with('{')).unwrap()).unwrap();
    assert_eq!(last["error"]["details"]["why"], "credential", "{written}");
    let given = place.task("ana", &task);
    assert_eq!(given["position"], "waiting", "{given} {written}");
}

/// A take munus made and could not answer is asked again under its id, and the task is carried,
/// once: munus answers the take as the one it made, never leaving the task with nobody on it.
///
/// Scenario: a proxy between the front and munus passes the front's first take on, so that munus
/// commits it, then closes the front's connection with no answer and refuses connections for
/// 600 ms, longer than a call of the front tries; ana sends `now`.
///
/// Expected behavior:
/// - the proxy withheld the take's answer, and every take it passed on was under that one id;
/// - the task ends answered `done: now`, and the agent was sent one message.
#[test]
fn a_take_munus_made_and_never_answered_is_carried_once() {
    let place = Place::made("take-unanswered");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::start(place.running.address().port(), Duration::from_millis(600));
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();

    let task = place.send("ana", "t1", &json!("now"), &[]);
    let (_, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(proxy.withheld.load(Ordering::SeqCst), "{written}");
    let takes = proxy.ids("take");
    assert!(
        takes.len() >= 2 && takes.iter().all(|id| *id == takes[0]),
        "{takes:?} {written}"
    );
    assert_eq!(answer, Some(json!("done: now")), "{written}");
    assert_eq!(agent.sends().len(), 1);
}

/// A report munus refuses is made once, and the task goes on without it: the agent's question is put,
/// and its answer ends the task.
///
/// Scenario: behind a proxy that answers each of the front's reports 501, `not_built`, ana sends
/// `ask`, and replies `warm` once the question reaches her.
///
/// Expected behavior:
/// - the task ends answered `done: ask warm`;
/// - the front made the report once.
#[test]
fn a_report_munus_refuses_is_made_once_and_the_task_goes_on() {
    let place = Place::made("unreported");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::not_building(place.running.address().port(), "report");
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let task = place.send("ana", "u1", &json!("ask"), &[]);
    let asked = place.reads("ana", &task, "input_required");

    let about = [json!(["about", ["task", task]])];
    place.send("ana", "u2", &json!("warm"), &about);
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(asked, "{written}");
    assert_eq!(answer, Some(json!("done: ask warm")), "{ended} {written}");
    assert_eq!(proxy.ids("report").len(), 1, "{written}");
}

/// A task munus names in a position this build does not know is read a pause apart, never waited on:
/// a wait that named another position would be answered at once, and the carry would read the
/// agent again and again with no pause.
///
/// Scenario: behind a proxy that says the position `taken` in each read as one no build knows, ana
/// sends `slow`; once the agent has it, it is told to finish.
///
/// Expected behavior:
/// - the task ends answered `done: slow`, no sooner than the first pause, a second, after it was sent;
/// - the front made no wait on it.
#[expect(
    clippy::disallowed_methods,
    reason = "this test measures on the system's clock that the front paused before it read the agent"
)]
#[test]
fn a_task_in_a_position_this_build_does_not_know_is_read_a_pause_apart() {
    let place = Place::made("unknown-position");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::renaming_taken(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let began = Instant::now();
    let task = place.send("ana", "p1", &json!("slow"), &[]);
    let sent = eventually(CARRIED, || agent.sends().len() == 1);

    agent.finish();
    let (ended, answer) = place.ended("ana", &task);
    let took = began.elapsed();

    let written = front.written();
    assert!(sent, "{written}");
    assert_eq!(answer, Some(json!("done: slow")), "{ended} {written}");
    let waits = proxy.ids("wait");
    assert!(waits.is_empty(), "{waits:?}: {written}");
    let read = agent.called("GetTask").len();
    assert!(
        took >= Duration::from_secs(1),
        "the agent read {read} times in {took:?}: {written}"
    );
}

/// An answer the agent gave at once, in a message, that munus did not take as the task left the
/// front, is made once the front has the task again: the agent is not sent the message again.
///
/// Scenario: behind a proxy that refuses the front's answers `not_holder`, as munus does on a task
/// another holds, ana sends `talk`, which the agent answers in a message, with no task; once the log
/// says that munus no longer holds the task for the front, answers go through again, and `bo`
/// releases the task by hand, so that the front takes it again.
///
/// Expected behavior:
/// - the task ends answered `said: talk`;
/// - the agent was sent one message.
#[test]
fn an_answer_munus_did_not_take_as_the_task_left_is_made_when_it_comes_back() {
    let place = Place::made("answer-left");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    proxy.switch("answer", Some(Switched::Refused));
    let task = place.send("ana", "e1", &json!("talk"), &[]);
    let lost = format!("{task}: munus no longer holds it for this front");
    let stopped = eventually(CARRIED, || front.written().contains(&lost));

    proxy.switch("answer", None);
    place.acted("bo", ("release", "e2"), &json!(["task", task]));
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(stopped, "{written}");
    assert_eq!(answer, Some(json!("said: talk")), "{ended} {written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// A refusal of the task's first message by the agent, which munus did not take as the task left the
/// front, is made once the front has the task again: the agent is not sent the message again.
///
/// Scenario: behind a proxy that refuses the front's messages `not_holder`, as munus does on a task
/// another holds, ana sends `refuse`, which the agent refuses for good, and whose refusal the front
/// cannot tell her; once the log says that munus no longer holds the task for the front, messages go
/// through again, and `bo` releases the task by hand, so that the front takes it again.
///
/// Expected behavior:
/// - no message joined the task as it left the front;
/// - the task ends refused `failed`, its last word the one that names the agent's refusal;
/// - the agent was sent one message.
#[test]
fn a_refusal_munus_did_not_take_as_the_task_left_is_made_when_it_comes_back() {
    let place = Place::made("refusal-left");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    proxy.switch("send", Some(Switched::Refused));
    let task = place.send("ana", "g1", &json!("refuse"), &[]);
    let lost = format!("{task}: munus no longer holds it for this front");
    let stopped = eventually(CARRIED, || front.written().contains(&lost));
    let told = place.joined("ana", &task);

    proxy.switch("send", None);
    place.acted("bo", ("release", "g2"), &json!(["task", task]));
    let (how, words, _) = place.refused("ana", &task);

    let written = front.written();
    assert!(stopped && told.is_empty(), "{told:?} {written}");
    assert_eq!(how, "refused failed", "{written}");
    let named = (words.as_str()).is_some_and(|words| words.starts_with("The agent refused"));
    assert!(named, "{words} {written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// A task the front's seat took again after munus's last answer to its carry, and before the carry
/// heard it, is carried again: the carry that answer stops as lost leaves no task held at munus with
/// nobody on it.
///
/// Scenario: behind a proxy, ana sends `talk`, and the front's answer is refused `not_holder`, as on
/// a task another holds; the carry takes the task again and makes the answer once more, whose
/// refusal the proxy holds back; meanwhile `bo` releases the task by hand, and the front's seat takes
/// it, and then cy's `slow`, so that its first take is noted; then the carry hears that refusal, and
/// answers go through once the answer was made a third time.
///
/// Expected behavior:
/// - the log says once that munus no longer holds the task for the front;
/// - the task ends answered `said: talk`;
/// - the agent was sent each message once.
#[test]
fn a_task_taken_again_before_its_carry_hears_it_is_lost_is_carried_again() {
    let place = Place::made("retaken-unheard");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let made = |name: &str, times: usize| {
        let came = eventually(CARRIED, || proxy.ids(name).len() == times);
        assert!(came, "{name} {:?} {}", proxy.ids(name), front.written());
    };
    proxy.switch("answer", Some(Switched::Held));
    let task = place.send("ana", "t1", &json!("talk"), &[]);
    made("answer", 1);
    proxy.switch("take", Some(Switched::Held));
    proxy.switch("answer", Some(Switched::Refused));
    made("take", 2);
    proxy.switch("answer", Some(Switched::Held));
    proxy.switch("take", None);
    made("answer", 2);

    place.acted("bo", ("release", "t2"), &json!(["task", task]));
    made("take", 3);
    place.send("cy", "t3", &json!("slow"), &[]);
    made("take", 4);
    proxy.switch("take", Some(Switched::Held));
    proxy.switch("answer", Some(Switched::Refused));
    made("answer", 3);
    proxy.switch("answer", None);
    proxy.switch("take", None);
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert_eq!(answer, Some(json!("said: talk")), "{ended} {written}");
    let lost = format!("{task}: munus no longer holds it for this front");
    assert_eq!(written.matches(&lost).count(), 1, "{written}");
    assert_eq!(agent.sends().len(), 2, "{written}");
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

/// A refusal munus took just before the front crashed ended the task: the next start, which reads
/// the agent's task canceled since, makes no refusal of another reason over it, and forgets the task
/// without a word in the log.
///
/// Scenario: munus behind two proxies, the outer answering each of the front's sends 501,
/// `not_built`, the inner passing the front's first `refuse` on and answering nothing; ana sends
/// `ask`, whose question munus does not take, so that the front cancels the agent's task and refuses
/// munus's `failed`, with no word; once munus has that refusal, the front is killed, and started
/// again with munus itself before it.
///
/// Expected behavior:
/// - the task ends refused `failed`, and the state file still names it after the kill;
/// - the next start forgets it, and its log says nothing of its refusal;
/// - the agent was sent one message.
#[test]
fn a_refusal_munus_took_before_a_crash_is_not_made_again_with_another_reason() {
    let place = Place::made("refused-before-crash");
    let agent = Agent::start(Ids::Forgotten);
    let inner = Proxy::unanswered(place.running.address().port(), "refuse");
    let outer = Proxy::not_building(inner.port, "send");
    let mut first = place.front_at(&agent, &[], outer.port.to_string());
    first.ready();

    let task = place.send("ana", "r1", &json!("ask"), &[]);
    let (how, _, _) = place.refused("ana", &task);
    let made = eventually(CARRIED, || inner.withheld.load(Ordering::SeqCst));
    first.killed();
    let kept = place.kept();
    let again = place.front(&agent, &[]);
    again.ready();
    let forgotten = eventually(CARRIED, || !place.kept().contains(&task));

    let written = again.written();
    assert_eq!(how, "refused failed", "{}", first.written());
    assert!(made && kept.contains(&task), "{kept} {}", first.written());
    assert!(forgotten, "{} {written}", place.kept());
    assert!(!written.contains("its refusal"), "{written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}

/// A state file lost while a question is open costs the sender nothing: the start without it finds
/// the question said already, and goes on with the agent's same task.
///
/// Scenario: over each binding, an agent that keeps message ids; ana sends `ask`, and the agent's
/// question reaches her; the front is killed and its state file removed; the front is started
/// again, and once the agent was sent the message a second time, ana replies `warm`.
///
/// Expected behavior:
/// - the task ends answered `done: ask warm`, the messages that joined it the question, once, ana's
///   reply, and the answer;
/// - the agent holds one task, and is never asked to cancel it.
#[test]
fn a_lost_state_file_leaves_an_open_question_open() {
    on_both_keeping(Ids::Kept, "lost-question", |place, agent| {
        let mut first = place.front(agent, &[]);
        first.ready();
        let task = place.send("ana", "q1", &json!("ask"), &[]);
        let asked = place.reads("ana", &task, "input_required");
        first.killed();
        std::fs::remove_file(place.at("front.state")).unwrap();

        let again = place.front(agent, &[]);
        again.ready();
        let resent = eventually(CARRIED, || agent.sends().len() == 2);
        let about = [json!(["about", ["task", task]])];
        place.send("ana", "q2", &json!("warm"), &about);
        let (ended, answer) = place.ended("ana", &task);

        let written = again.written();
        assert!(asked && resent, "{ended} {written}");
        assert_eq!(answer, Some(json!("done: ask warm")), "{ended} {written}");
        let joined = place.joined("ana", &task);
        assert_eq!(joined, ["which tone?", "warm", "done: ask warm"]);
        assert_eq!(agent.tasks(), 1, "{written}");
        assert!(agent.called("CancelTask").is_empty(), "{written}");
    });
}

/// A munus older than the front, which has not built the wait on a seat, ends the front with its
/// refusal: no wait changes that answer, and the front never asks for it each second.
///
/// Scenario: ana sends `slow`; once it reads `working`, the front is killed, and started again with
/// its state file behind a proxy that answers each wait on a seat 501, `not_built`.
///
/// Expected behavior:
/// - the front exits with a class other than 0, its last line munus's refusal, `not_built`, saying
///   what munus stopped at, after no other line but `front.ready`;
/// - ana's task is `waiting` again at munus, and the state file still names it.
#[test]
fn a_munus_older_than_the_front_ends_it_with_its_refusal() {
    let place = Place::made("older");
    let agent = Agent::start(Ids::Forgotten);
    let mut first = place.front(&agent, &[]);
    first.ready();
    let task = place.send("ana", "o1", &json!("slow"), &[]);
    let working = place.reads("ana", &task, "working");
    first.killed();

    let proxy = Proxy::older(place.running.address().port());
    let mut front = place.front_at(&agent, &[], proxy.port.to_string());
    let status = front.exited(Duration::from_secs(10));
    let written = front.out.text();

    assert!(working, "{written}");
    let code = status.and_then(|status| status.code());
    assert!(code.is_some_and(|code| code != 0), "{code:?} {written}");
    let lines: Vec<Value> = (written.lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "{written}");
    assert_eq!(lines[0]["event"], "front.ready", "{written}");
    assert_eq!(lines[1]["error"]["reason"], "not_built", "{written}");
    assert_eq!(lines[1]["error"]["details"]["stop"], STOP, "{written}");
    let given = place.task("ana", &task);
    assert_eq!(given["position"], "waiting", "{given} {written}");
    assert!(place.kept().contains(&task), "{}", place.kept());
}
