// SPDX-License-Identifier: Apache-2.0
//! What an act at an address where nothing listens answers, through the client of munus over
//! HTTP: `not_running` where no attempt of it may have reached a server, which gives it up, so that
//! the same line is a new act, sent to the session's server as it is then; and `unsure` once one
//! may have, as for a retry sent again, whatever its address met then. An act that another run has
//! picked up is not given up, so that two runs of one line at once make no act twice.

use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use client::Retry;
use munus_cli::session::{Kept, Session, Sessions};
use munus_cli::{Call, Plane, SystemPlane, SystemRandom, Tree, Unanswered};
use serde_json::{Value, json};
use wire::{
    Act, ActName, Fact, FactKind, Health, Open, Read, Receipt, Seen, Signal, Signalled, Text,
    Until, Waited,
};

use super::{scripted, world_of};
use crate::sessions::{Failed, KEPT, KEY, Place, answered, kept};

/// An act no attempt of which reached a server is `not_running`, and given up; a retry sent again,
/// as one that may have landed, is `unsure`, with `munus again <id>`, though its address still
/// refuses.
///
/// Scenario: a session `ana` at a loopback address where nothing listens, the client making one
/// attempt of each call; `munus send agent/bo --text status`; then the session keeping a send to
/// `agent/bo` saying `status` whose answer was lost before, its retry at that address; `munus
/// again <id>` of it; then the same send line, which sends that act again.
///
/// Expected behavior:
/// - the send answers `not_running`, naming the session's address, and the session keeps no act;
/// - `again` and the same line each answer `unsure` with the kept act's id, whose one next action
///   is `munus again <id>`;
/// - the session still keeps the act, and that one alone.
#[test]
fn an_act_that_reached_no_server_is_not_running_and_sent_again_is_unsure() -> Result<(), Failed> {
    let place = Place::new("unreached")?;
    let nobody = scripted::nobody();
    let mut session = place.session(KEY);
    session.server = format!("http://{}", nobody.address());
    let sessions = Sessions::at(&place.state())?;
    sessions.write(&session, &SystemRandom)?;
    let once = SystemPlane::trying(std::num::NonZeroU32::MIN);
    let tree = munus_cli::tree_in(world_of(&place, once))?;
    let line = ["send", "agent/bo", "--text", "status"];
    let (id, to) = KEPT[0];
    let mut lost = kept(id, to)?.value();
    *lost
        .pointer_mut("/retry/server")
        .ok_or("a retry's server")? = json!(session.server);

    let sent = answered(&tree, &line)?;
    let given_up = place.kept(KEY)?.ok_or("ana's session")?;
    session.unsure = vec![Kept::read(&lost).ok_or("a kept act")?];
    sessions.write(&session, &SystemRandom)?;
    let again = answered(&tree, &["again", id])?;
    let same = answered(&tree, &line)?;

    assert_eq!(sent["error"]["reason"], "not_running", "{sent}");
    assert_eq!(sent["error"]["details"]["server"], session.server, "{sent}");
    assert!(given_up.unsure.is_empty(), "{:?}", given_up.unsure);
    for unsure in [&again, &same] {
        assert_eq!(unsure["error"]["reason"], "unsure", "{unsure}");
        assert_eq!(unsure["error"]["details"]["id"], id, "{unsure}");
        assert_eq!(
            unsure["next_actions"][0]["command"],
            format!("munus again {id}")
        );
    }
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    let ids: Vec<&str> = after.unsure.iter().map(|kept| kept.id.as_str()).collect();
    assert_eq!(ids, [id]);
    Ok(())
}

/// The client of munus over HTTP, making one attempt of each call, whose answer to a start opens
/// the hold `hold-1`, which the scripted server's receipt does not; and which holds what came of
/// an act at its gate, where it has one.
struct Opening {
    /// The client.
    plane: SystemPlane,
    /// Where what came of an act waits, before the command is given it.
    gate: Option<Gate>,
}

/// Where a run waits between what came of its act and settling it, so that a test says in which
/// order two runs settle.
struct Gate {
    /// Says that what came is there.
    came: Mutex<Sender<()>>,
    /// Lets the run settle it.
    go: Mutex<Receiver<()>>,
}

impl Opening {
    /// Returns what came of `act`: `answer`, with the hold a start opens, once the gate lets it go.
    fn opened(
        &self,
        act: &Act,
        answer: Result<Receipt, Unanswered>,
    ) -> Result<Receipt, Unanswered> {
        if let Some(gate) = &self.gate {
            let _ = (gate.came.lock().unwrap_or_else(PoisonError::into_inner)).send(());
            let _ = (gate.go.lock().unwrap_or_else(PoisonError::into_inner)).recv_timeout(WAIT);
        }
        let mut receipt = answer?;
        if act.act == Open::Known(ActName::Take) {
            let hold = Text::new("hold-1").map_err(|said| Unanswered::Fault(said.to_string()))?;
            receipt.opened.push(Fact::new(FactKind::Hold, hold));
        }
        Ok(receipt)
    }
}

impl Plane for Opening {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        self.opened(act, self.plane.act(call, act))
    }

    fn again(&self, call: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered> {
        let act = (serde_json::from_str(retry.body()))
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        self.opened(&act, self.plane.again(call, retry))
    }

    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        self.plane.signal(call, signal)
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        self.plane.read(call, read)
    }

    fn wait(
        &self,
        call: &Call<'_>,
        read: &Read,
        until: (u16, Until),
    ) -> Result<Waited, Unanswered> {
        self.plane.wait(call, read, until)
    }

    fn ready(&self, call: &Call<'_>) -> Result<(), Unanswered> {
        self.plane.ready(call)
    }

    fn health(&self, call: &Call<'_>) -> Result<Health, Unanswered> {
        self.plane.health(call)
    }
}

/// The session `ana`, kept at `address`, where it was registered, and the tree of `place` whose
/// plane is [`Opening`]'s.
fn registered_at(place: &Place, address: SocketAddr) -> Result<(Session, Tree), Failed> {
    let mut session = place.session(KEY);
    session.server = format!("http://{address}");
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    Ok((session, tree_of(place, None)?))
}

/// The tree of `place` whose plane is [`Opening`]'s, with `gate`.
fn tree_of(place: &Place, gate: Option<Gate>) -> Result<Tree, Failed> {
    let opening = Opening {
        plane: SystemPlane::trying(std::num::NonZeroU32::MIN),
        gate,
    };
    Ok(munus_cli::tree_in(world_of(place, opening))?)
}

/// The longest a test waits for a run it started, and a run for the test.
const WAIT: Duration = Duration::from_secs(3);

/// A run of the program on a thread of its own, its act answered, or refused by its address, and
/// not settled yet.
struct Running {
    /// Lets the run settle its act.
    go: Sender<()>,
    /// The run, which gives the line it printed.
    run: JoinHandle<Result<String, String>>,
}

impl Running {
    /// Starts `line` in a world of its own at `place`, and returns once something came of its act.
    fn start(place: &Place, line: &[&str]) -> Result<Self, Failed> {
        let (came, on_came) = channel();
        let (go, on_go) = channel();
        let gate = Gate {
            came: Mutex::new(came),
            go: Mutex::new(on_go),
        };
        let tree = tree_of(place, Some(gate))?;
        let line: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
        let run = std::thread::spawn(move || {
            let words: Vec<&str> = line.iter().map(String::as_str).collect();
            (answered(&tree, &words).map(|line| line.to_string())).map_err(|said| said.to_string())
        });
        on_came.recv_timeout(WAIT)?;
        Ok(Self { go, run })
    }

    /// Lets the run settle its act, and returns what it printed.
    fn ended(self) -> Result<Value, Failed> {
        self.go.send(())?;
        let line = self.run.join().map_err(|_| "the run panicked")??;
        Ok(serde_json::from_str(&line)?)
    }
}

/// An act that reached no server is given up: once the session is registered at the port its
/// server was started on again, the same line is a new act, admitted there, and nothing is left
/// unsure.
///
/// Scenario: a session `ana` registered at a loopback address where nothing listens now, as once
/// its server stopped; a scripted server started on another port, which answers each act with its
/// receipt. Through the client of munus over HTTP: `munus send agent/bo --text hi`; `munus register
/// --role agent --data data --port <the new port> --space dev`; the same send line; `munus
/// session`.
///
/// Expected behavior:
/// - the first send answers `not_running`, naming the old address, and the session keeps no act;
/// - the start answers the session at the new server;
/// - the same send line prints its receipt, and the new server hears the start, then that send to
///   `agent/bo` saying `hi`, and nothing more;
/// - `munus session` names the new server and no unsure act.
#[test]
fn an_act_that_reached_no_server_is_given_up_and_the_same_line_lands_at_the_new_port()
-> Result<(), Failed> {
    let place = Place::new("moved")?;
    let nobody = scripted::nobody();
    let (session, tree) = registered_at(&place, nobody.address())?;
    let moved = scripted::Scripted::start(vec![scripted::Step::Receipt]);
    let port = moved.address().port().to_string();
    let line = ["send", "agent/bo", "--text", "hi"];

    let unreached = answered(&tree, &line)?;
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    let start = [
        "register", "--role", "agent", "--data", "data", "--port", &port, "--space", "dev",
    ];
    let started = answered(&tree, &start)?;
    let sent = answered(&tree, &line)?;
    let shown = answered(&tree, &["session"])?;

    let server = format!("http://127.0.0.1:{port}");
    assert_eq!(unreached["error"]["reason"], "not_running", "{unreached}");
    assert_eq!(unreached["error"]["details"]["server"], session.server);
    assert_eq!(started["result"]["register"]["server"], server, "{started}");
    assert!(sent["result"]["id"].is_string(), "{sent}");
    let take: Value = serde_json::from_str(&moved.heard().body)?;
    assert_eq!(take["act"], "take", "{take}");
    let heard: Value = serde_json::from_str(&moved.heard().body)?;
    assert_eq!(
        (&heard["act"], &heard["declared"], &heard["content"]),
        (&json!("send"), &json!(["agent/bo"]), &json!("hi")),
        "{heard}"
    );
    assert_eq!(moved.rest().len(), 0);
    assert_eq!(
        (
            &shown["result"]["session"]["server"],
            &shown["result"]["session"]["unsure"]
        ),
        (&json!(server), &json!([])),
        "{shown}"
    );
    assert!(kept.unsure.is_empty(), "{:?}", kept.unsure);
    Ok(())
}

/// Where the server comes back on the port the session names, the same line, run again after
/// `not_running`, is admitted there, and nothing is left unsure.
///
/// Scenario: a session `ana` registered at a loopback address where nothing listens now; through
/// the client of munus over HTTP, `munus send agent/bo --text hi`; then a scripted server started
/// on that same address, which answers each act with its receipt; the same send line; `munus
/// session`.
///
/// Expected behavior:
/// - the first send answers `not_running`;
/// - the second prints its receipt, and the server hears one send to `agent/bo` saying `hi`, and
///   nothing more;
/// - `munus session` names the same server and no unsure act.
#[test]
fn the_same_line_after_not_running_lands_where_the_server_comes_back() -> Result<(), Failed> {
    let place = Place::new("back")?;
    let nobody = scripted::nobody();
    let address = nobody.address();
    let (session, tree) = registered_at(&place, address)?;
    let line = ["send", "agent/bo", "--text", "hi"];

    let unreached = answered(&tree, &line)?;
    drop(nobody);
    let back = scripted::Scripted::start_at(address, vec![scripted::Step::Receipt]);
    let sent = answered(&tree, &line)?;
    let shown = answered(&tree, &["session"])?;

    assert_eq!(unreached["error"]["reason"], "not_running", "{unreached}");
    assert!(sent["result"]["id"].is_string(), "{sent}");
    let heard: Value = serde_json::from_str(&back.heard().body)?;
    assert_eq!(
        (&heard["act"], &heard["declared"], &heard["content"]),
        (&json!("send"), &json!(["agent/bo"]), &json!("hi")),
        "{heard}"
    );
    assert_eq!(back.rest().len(), 0);
    assert_eq!(
        (
            &shown["result"]["session"]["server"],
            &shown["result"]["session"]["unsure"]
        ),
        (&json!(session.server), &json!([])),
        "{shown}"
    );
    Ok(())
}

/// An act that a second run picked up while the first met no server is not given up by the first:
/// where the second's answer is lost, the act is still sent again under its id, and never made
/// twice.
///
/// Scenario: a session `ana` at a loopback address where nothing listens. `munus send agent/bo
/// --text hi` runs on a thread, its connection refused, and waits there; a scripted server starts
/// at that address, which drops two calls and answers the third with its receipt; a second run
/// picks the act up, by the same line, then, in a place of its own, by `munus again <id>`, and its
/// call is dropped. The first run ends, then the second; then `munus again <id>`, and the same
/// line.
///
/// Expected behavior:
/// - the first run answers `not_running`, and the second `unsure` with the act's id;
/// - `munus again <id>` answers `unsure` with the same id, and the same line prints the receipt of
///   that id;
/// - the server hears the same bytes three times, and nothing more; nothing is left unsure.
#[test]
fn an_act_another_run_picked_up_is_not_given_up_and_never_made_twice() -> Result<(), Failed> {
    let line = ["send", "agent/bo", "--text", "hi"];
    for by_its_id in [false, true] {
        let place = Place::new("picked-up")?;
        let nobody = scripted::nobody();
        let address = nobody.address();
        let (_, tree) = registered_at(&place, address)?;

        let first = Running::start(&place, &line)?;
        let kept = place.kept(KEY)?.ok_or("ana's session")?;
        let id = kept.unsure.first().ok_or("the act kept")?.id.clone();
        drop(nobody);
        let lost = scripted::Step::Drop;
        let script = vec![lost.clone(), lost, scripted::Step::Receipt];
        let back = scripted::Scripted::start_at(address, script);
        let by_id = ["again", id.as_str()];
        let second = Running::start(&place, if by_its_id { &by_id } else { &line })?;
        let first = first.ended()?;
        let second = second.ended()?;
        let again = answered(&tree, &by_id)?;
        let same = answered(&tree, &line)?;

        assert_eq!(first["error"]["reason"], "not_running", "{first}");
        for unsure in [&second, &again] {
            assert_eq!(unsure["error"]["reason"], "unsure", "{unsure}");
            assert_eq!(unsure["error"]["details"]["id"], id.as_str(), "{unsure}");
        }
        assert_eq!(same["result"]["id"], id.as_str(), "{same}");
        let bodies = [back.heard().body, back.heard().body, back.heard().body];
        assert_eq!(bodies[0], bodies[1]);
        assert_eq!(bodies[0], bodies[2]);
        assert_eq!(back.rest().len(), 0);
        let after = place.kept(KEY)?.ok_or("ana's session")?;
        assert!(after.unsure.is_empty(), "{:?}", after.unsure);
    }
    Ok(())
}

/// A start that a second run picked up while the first met no server begins its session where it
/// lands, though the first was refused.
///
/// Scenario: a loopback address where nothing listens, and a key `fresh` at which no session is
/// kept. `munus register --role agent --data data --port <its port> --key fresh` runs on a thread,
/// its connection refused, and waits there; a scripted server starts at that address, which answers
/// with a receipt; the same line, run again, lands. The first run ends, then the second; then
/// `munus session --key fresh`.
///
/// Expected behavior:
/// - the first run answers `not_running`, and the second the session at `hold-1`;
/// - `munus session` shows the session at that server, with nothing unsure;
/// - the server hears one start, and nothing more.
#[test]
fn a_start_another_run_picked_up_begins_its_session_where_it_lands() -> Result<(), Failed> {
    let place = Place::new("start-picked-up")?;
    let nobody = scripted::nobody();
    let address = nobody.address();
    let port = address.port().to_string();
    let start = [
        "register", "--role", "agent", "--data", "data", "--port", &port, "--key", "fresh",
    ];

    let first = Running::start(&place, &start)?;
    drop(nobody);
    let back = scripted::Scripted::start_at(address, vec![scripted::Step::Receipt]);
    let second = Running::start(&place, &start)?;
    let first = first.ended()?;
    let second = second.ended()?;
    let shown = answered(&tree_of(&place, None)?, &["session", "--key", "fresh"])?;

    assert_eq!(first["error"]["reason"], "not_running", "{first}");
    assert_eq!(second["result"]["register"]["hold"], "hold-1", "{second}");
    let session = &shown["result"]["session"];
    assert_eq!(
        (&session["key"], &session["server"], &session["unsure"]),
        (
            &json!("fresh"),
            &json!(format!("http://{address}")),
            &json!([])
        ),
        "{shown}"
    );
    back.heard();
    assert_eq!(back.rest().len(), 0);
    Ok(())
}

/// Each run that picks up an act it did not make says so in the session's file: an attend, which
/// sends the session's takes again, as the same line and `munus again` do. So an act that such a
/// run sent is not given up where that run meets no server.
///
/// Scenario: in a place, `munus pull task-1`, then a take of `task-gone` whose answer was lost
/// before, kept in the session, which the plane is unreached for; then `munus attend`.
///
/// Expected behavior:
/// - the file as it was kept says of the take that no other run sent it, and so does one that says
///   nothing of it, as an earlier release wrote it;
/// - after the attend, which sent it again, the session still keeps the take, and says that another
///   run sent it.
#[test]
fn an_attend_says_that_it_picked_up_the_take_it_sends_again() -> Result<(), Failed> {
    let place = Place::new("attend-picks-up")?;
    let tree = place.tree(&[])?;
    answered(&tree, &["pull", "task-1"])?;
    let sessions = Sessions::at(&place.state())?;
    let mut session = place.kept(KEY)?.ok_or("ana's session")?;
    let mut take = kept(KEPT[0].0, KEPT[0].1)?;
    take.says = json!({ "leaf": "take", "args": { "task": "task-gone" } }).to_string();
    let body = take.retry.body().replace("\"send\"", "\"take\"");
    let mut act: Act = serde_json::from_str(&body)?;
    act.declared = vec![json!("task-gone")];
    act.content = None;
    let (server, principal) = (take.retry.server(), take.retry.principal());
    take.retry = Retry::of(server, principal, take.retry.space(), &act)?;
    let mut before = take.value();
    let written = before["again"].take();
    before.as_object_mut().ok_or("an act")?.remove("again");
    let earlier = Kept::read(&before).ok_or("a kept act")?;
    session.unsure = vec![earlier.clone()];
    sessions.write(&session, &SystemRandom)?;

    answered(&tree, &["attend"])?;

    let order = place.plane.order();
    assert!(order.contains(&"again take".to_owned()), "{order:?}");
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    let left: Vec<Value> = after.unsure.iter().map(Kept::value).collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["id"], KEPT[0].0);
    assert_eq!(left[0]["again"], true, "{left:?}");
    assert_eq!(written, json!(false));
    assert_eq!(earlier, take);
    Ok(())
}
