// SPDX-License-Identifier: Apache-2.0
//! What an act at an address where nothing listens answers, through the client of munus over
//! HTTP: `not_running` where no attempt of it may have reached a server, which gives it up, so that
//! the same line is a new act, sent to the session's server as it is then; and `unsure` once one
//! may have, as for a retry sent again, whatever its address met then.

use std::net::SocketAddr;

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
/// the hold `hold-1`, which the scripted server's receipt does not.
struct Opening(SystemPlane);

impl Plane for Opening {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        let mut receipt = self.0.act(call, act)?;
        if act.act == Open::Known(ActName::Take) {
            let hold = Text::new("hold-1").map_err(|said| Unanswered::Fault(said.to_string()))?;
            receipt.opened.push(Fact::new(FactKind::Hold, hold));
        }
        Ok(receipt)
    }

    fn again(&self, call: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered> {
        self.0.again(call, retry)
    }

    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        self.0.signal(call, signal)
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        self.0.read(call, read)
    }

    fn wait(
        &self,
        call: &Call<'_>,
        read: &Read,
        until: (u16, Until),
    ) -> Result<Waited, Unanswered> {
        self.0.wait(call, read, until)
    }

    fn ready(&self, call: &Call<'_>) -> Result<(), Unanswered> {
        self.0.ready(call)
    }

    fn health(&self, call: &Call<'_>) -> Result<Health, Unanswered> {
        self.0.health(call)
    }
}

/// The session `ana`, kept at `address`, where it was registered, and the tree of `place` whose
/// plane is [`Opening`]'s.
fn registered_at(place: &Place, address: SocketAddr) -> Result<(Session, Tree), Failed> {
    let mut session = place.session(KEY);
    session.server = format!("http://{address}");
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let once = Opening(SystemPlane::trying(std::num::NonZeroU32::MIN));
    Ok((session, munus_cli::tree_in(world_of(place, once))?))
}

/// An act that reached no server is given up: once the session is registered at the port its
/// server was started on again, the same line is a new act, admitted there, and nothing is left
/// unsure.
///
/// Scenario: a session `ana` registered at a loopback address where nothing listens now, as once
/// its server stopped; a scripted server started on another port, which answers each act with its
/// receipt. Through the client of munus over HTTP: `munus send agent/bo --text hi`; `munus
/// register --data data --port <the new port> --space dev`; the same send line; `munus session`.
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
        "register", "--data", "data", "--port", &port, "--space", "dev",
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
