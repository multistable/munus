// SPDX-License-Identifier: Apache-2.0
//! The act leaves and `again`: each act of the wire's form, made as the session's seat; its retry
//! kept before its first attempt, so that a lost answer, the same line run again, a leaf cut at
//! its limit and `munus again` each send the act once; two sessions' retries apart; and what only
//! a session's world gives.

#[cfg(test)]
#[expect(
    dead_code,
    reason = "the client's scripted server, shared whole, holds steps these tests do not take"
)]
#[path = "../../../../client/tests/client/scripted.rs"]
pub mod scripted;

mod about;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use client::Retry;
use munus_cli::session::{SESSION, STATE_DIR, Sessions};
use munus_cli::{Call, Clock, Plane, Ran, SystemPlane, SystemRandom, Unanswered, World};
use serde_json::{Value, json};
use wire::{Act, Receipt};

use super::{Failed, KEY, Place, answered};

/// Returns the acts `place`'s plane was given as never sent, each as the wire writes it, its id
/// aside.
fn given(place: &Place) -> Result<Vec<Value>, Failed> {
    let mut acts = Vec::new();
    for act in place.plane.given() {
        let mut act: Value = serde_json::from_str(&act)?;
        act.as_object_mut().ok_or("an act")?.remove("id");
        acts.push(act);
    }
    Ok(acts)
}

/// Returns the reason a line refused with, and its details; nulls for a result.
fn refused(line: &Value) -> (Value, Value) {
    let error = line.get("error");
    let of = |key: &str| (error.and_then(|error| error.get(key)).cloned()).unwrap_or(Value::Null);
    (of("reason"), of("details"))
}

/// Returns the world of `place` whose plane is `plane`, `MUNUS_KEY` set to `ana`.
fn world_of(place: &Place, answering: impl Plane + 'static) -> World {
    let state = place.state();
    World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        answering,
    )
}

/// Each act leaf makes its act of the wire's form, as the session's seat, and prints its receipt.
///
/// Scenario: in a place whose session `ana` holds the open turn `n-1`, each act leaf run once:
/// `send` to `agent/bo` naming nothing of its turn, then `--turn none` with a deadline, then
/// `--as owner`; `answer`, `report --complete`, `refuse --reason declined`, `release`, `cancel`
/// and `take`, each on `task-1`.
///
/// Expected behavior:
/// - the plane is given each act whole, as the wire's forms have it: the first send names the open
///   turn, the second states its deadline and `turn: none`, the third is made as `owner`; each
///   other is made as `agent/ana`, under the session's hold at its incarnation;
/// - each line prints a receipt of a 32-digit id.
#[test]
fn each_act_leaf_makes_its_act_of_the_wire_s_form() -> Result<(), Failed> {
    let place = Place::new("forms")?;
    let mut session = place.session(KEY);
    session.open = Some("n-1".to_owned());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let tree = place.tree(&[])?;
    let lines: [&[&str]; 9] = [
        &["send", "agent/bo", "--text", "status"],
        &[
            "send",
            "agent/bo",
            "--text",
            "status",
            "--turn",
            "none",
            "--deadline",
            "7200",
        ],
        &["send", "agent/bo", "--text", "status", "--as", "owner"],
        &["answer", "task-1", "--text", "ready"],
        &["report", "task-1", "--complete"],
        &["refuse", "task-1", "--reason", "declined"],
        &["release", "task-1"],
        &["cancel", "task-1"],
        &["take", "task-1"],
    ];

    let mut printed = Vec::new();
    for line in lines {
        printed.push(answered(&tree, line)?);
    }

    let as_ana = json!({ "seat": "agent/ana" });
    let task = json!([["task", "task-1"]]);
    let sent = |made_as: &Value, declared: Value| json!({ "act": "send", "as": made_as, "declared": declared, "content": "status" });
    let under = json!({ "hold": "hold-0", "incarnation": "1" });
    let mut acts = given(&place)?;
    let unders: Vec<Value> = (acts.iter_mut())
        .filter_map(|act| act.as_object_mut()?.remove("under"))
        .collect();
    assert_eq!(unders, vec![under; 8], "each act but the one as `owner`");
    assert_eq!(
        acts,
        [
            sent(&as_ana, json!(["agent/bo", ["turn", "n-1"]])),
            sent(
                &as_ana,
                json!(["agent/bo", ["deadline", "7200"], ["turn", "none"]])
            ),
            sent(&json!("owner"), json!(["agent/bo", ["turn", "n-1"]])),
            json!({ "act": "answer", "as": as_ana, "declared": task, "content": "ready" }),
            json!({ "act": "report", "as": as_ana, "declared": ["completion", ["task", "task-1"]] }),
            json!({ "act": "refuse", "as": as_ana, "declared": [["reason", "declined"], ["task", "task-1"]] }),
            json!({ "act": "release", "as": as_ana, "declared": task }),
            json!({ "act": "cancel", "as": as_ana, "declared": task }),
            json!({ "act": "take", "as": as_ana, "declared": task }),
        ]
    );
    for line in &printed {
        assert_eq!(
            line["result"]["id"].as_str().map(str::len),
            Some(32),
            "{line}"
        );
    }
    Ok(())
}

/// `send --wake` asks for a wake at the seat it sends to, and a send without it asks for none:
/// the act the plane is given says which.
///
/// Scenario: in a place, `munus send agent/bo --text status --wake`, then the same send without
/// `--wake` (§8.4, rule 7: a send asks for a wake by one field).
///
/// Expected behavior:
/// - the plane is given the first with `wake: true`, and the second with no `wake`;
/// - each is a send to `agent/bo`, made as `agent/ana`, carrying `status`.
#[test]
fn send_wake_asks_for_a_wake_and_a_send_without_it_asks_none() -> Result<(), Failed> {
    let place = Place::new("wake")?;
    let tree = place.tree(&[])?;

    answered(&tree, &["send", "agent/bo", "--text", "status", "--wake"])?;
    answered(&tree, &["send", "agent/bo", "--text", "status"])?;

    let under = json!({ "hold": "hold-0", "incarnation": "1" });
    let sent = json!({ "act": "send", "as": { "seat": "agent/ana" }, "declared": ["agent/bo"], "content": "status", "under": under });
    let mut woken = sent.clone();
    woken["wake"] = json!(true);
    assert_eq!(given(&place)?, [woken, sent]);
    Ok(())
}

/// A send offers the wait on the task it opened, by the task's id, which a wait takes, and never by
/// the receipt's own id, which is the act's.
///
/// Scenario: in a place, `munus send agent/opens --text status`, whose receipt names the task
/// `task-1` beside a hold; then `munus send agent/bo --text status`, whose receipt names no task.
///
/// Expected behavior:
/// - the first's one next action is `munus wait task-1`, which names no id of the receipt's own;
/// - the second offers none.
#[test]
fn a_send_offers_the_wait_on_the_task_it_opened() -> Result<(), Failed> {
    let place = Place::new("opens")?;
    let tree = place.tree(&[])?;

    let opened = answered(&tree, &["send", "agent/opens", "--text", "status"])?;
    let none = answered(&tree, &["send", "agent/bo", "--text", "status"])?;

    let commands = |line: &Value| -> Vec<Value> {
        (line["next_actions"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter())
        .map(|next| next["command"].clone())
        .collect()
    };
    assert_eq!(commands(&opened), [json!("munus wait task-1")], "{opened}");
    let id = opened["result"]["id"].as_str().ok_or("a receipt's id")?;
    assert!(!opened["next_actions"].to_string().contains(id), "{opened}");
    assert_eq!(commands(&none), Vec::<Value>::new(), "{none}");
    Ok(())
}

/// The same line, run again after its answer was lost, sends the kept retry again under its id,
/// and lands; the retry is then gone.
///
/// Scenario: in a place, `munus send agent/once --text status`, whose first answer the plane
/// loses; then the same line again.
///
/// Expected behavior:
/// - the first answers `unsure` with the act's id, whose one next action is `munus again <id>`,
///   and the session keeps that id;
/// - the second prints the receipt of that same id;
/// - the plane was given one act as never sent, and its bytes again once, the same bytes;
/// - the session keeps nothing of it after.
#[test]
fn the_same_line_goes_through_again() -> Result<(), Failed> {
    let place = Place::new("same")?;
    let tree = place.tree(&[])?;
    let line = ["send", "agent/once", "--text", "status"];

    let first = answered(&tree, &line)?;
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    let second = answered(&tree, &line)?;

    let id = first["error"]["details"]["id"].as_str().ok_or("an id")?;
    assert_eq!(first["error"]["reason"], "unsure");
    assert_eq!(
        first["next_actions"][0]["command"],
        format!("munus again {id}")
    );
    assert!(kept.unsure.iter().any(|kept| kept.id == id));
    assert_eq!(second["result"]["id"], id);
    assert_eq!(place.plane.given().len(), 1);
    assert_eq!(place.plane.again(), place.plane.given());
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    assert!(after.unsure.iter().all(|kept| kept.id != id));
    Ok(())
}

/// A plane that waits, once it is given an act, until the test lets it answer, and then loses it.
struct Waiting {
    /// Says that the plane was given an act.
    entered: Mutex<Sender<()>>,
    /// Lets the plane answer.
    go: Mutex<Receiver<()>>,
}

impl Waiting {
    /// Says it was given an act, waits to be let go, and loses the answer.
    fn lost(&self) -> Result<Receipt, Unanswered> {
        let _ = (self.entered.lock().unwrap_or_else(PoisonError::into_inner)).send(());
        let _ = (self.go.lock().unwrap_or_else(PoisonError::into_inner)).recv();
        Err(Unanswered::Unsure)
    }
}

/// A [`Waiting`] plane, as a world holds it.
struct Held(Arc<Waiting>);

impl Plane for Held {
    fn act(&self, _: &Call<'_>, _: &Act) -> Result<Receipt, Unanswered> {
        self.0.lost()
    }

    fn again(&self, _: &Call<'_>, _: &Retry) -> Result<Receipt, Unanswered> {
        self.0.lost()
    }

    fn signal(&self, _: &Call<'_>, _: &wire::Signal) -> Result<wire::Signalled, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn read(&self, _: &Call<'_>, _: &wire::Read) -> Result<wire::Seen, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn wait(
        &self,
        _: &Call<'_>,
        _: &wire::Read,
        _: (u16, wire::Until),
    ) -> Result<wire::Waited, Unanswered> {
        Err(Unanswered::Unreached)
    }
}

/// A clock whose limit passes once the plane has been given an act.
struct Cut {
    /// Says that the plane was given an act.
    entered: Mutex<Receiver<()>>,
}

impl Clock for Cut {
    fn wait(&self, _: &Receiver<Ran>, _: Duration) -> Result<Ran, RecvTimeoutError> {
        let _ = (self.entered.lock().unwrap_or_else(PoisonError::into_inner))
            .recv_timeout(Duration::from_secs(3));
        Err(RecvTimeoutError::Timeout)
    }
}

/// A leaf cut at its limit, mid-call, leaves its act's retry kept, so that the same line, which
/// `timed_out` offers, sends it again.
///
/// Scenario: in a place whose plane waits once given an act, and a clock whose limit passes as
/// soon as it is given one, `munus send agent/bo --text status`; the session read at once, then
/// the plane let go.
///
/// Expected behavior:
/// - the line answers `timed_out`;
/// - the session already keeps one act that is a send to `agent/bo`.
#[test]
fn a_leaf_cut_at_its_limit_leaves_its_retry() -> Result<(), Failed> {
    let place = Place::new("cut")?;
    let (entered, on_entered) = channel();
    let (go, on_go) = channel();
    let waiting = Arc::new(Waiting {
        entered: Mutex::new(entered),
        go: Mutex::new(on_go),
    });
    let tree = munus_cli::tree_in(world_of(&place, Held(Arc::clone(&waiting))))?;
    let words: Vec<String> = ["send", "agent/bo", "--text", "status"]
        .iter()
        .map(|word| (*word).to_owned())
        .collect();
    let clock = Cut {
        entered: Mutex::new(on_entered),
    };

    let answered = munus_cli::answer(&tree, &words, &munus_cli::Settings::default(), &clock)?;
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    go.send(())?;

    let line: Value = serde_json::from_str(&answered.output().line()?)?;
    assert_eq!(line["error"]["reason"], "timed_out");
    let sends = (kept.unsure.iter())
        .filter(|kept| kept.retry.body().contains("\"agent/bo\""))
        .count();
    assert_eq!(sends, 1, "{:?}", kept.unsure);
    Ok(())
}

/// Two sessions' retries never mix: the same line in another session is an act of its own, and
/// `again` finds no act that another session keeps.
///
/// Scenario: in a place, `munus send agent/lost --text status` as `ana`, whose answer is lost;
/// then the same line as `bo`, and `munus again` of `ana`'s act's id as `bo`.
///
/// Expected behavior:
/// - `bo`'s line sends an act of its own, under another id, as never sent;
/// - `again` as `bo` answers `unknown_name` with `ana`'s id, offering `munus session`;
/// - `ana`'s session keeps her act, and `bo`'s keeps his own alone.
#[test]
fn two_sessions_retries_never_mix() -> Result<(), Failed> {
    let place = Place::new("apart")?;
    let line = ["send", "agent/lost", "--text", "status"];
    let as_bo = place.tree(&[("MUNUS_KEY", Some("bo"))])?;

    let hers = answered(&place.tree(&[])?, &line)?;
    let his = answered(&as_bo, &line)?;
    let id = hers["error"]["details"]["id"].as_str().ok_or("ana's id")?;
    let again = answered(&as_bo, &["again", id])?;

    let his_id = his["error"]["details"]["id"].as_str().ok_or("bo's id")?;
    assert_ne!(his_id, id);
    assert_eq!(
        (place.plane.given().len(), place.plane.again().len()),
        (2, 0)
    );
    assert_eq!(
        refused(&again),
        (json!("unknown_name"), json!({ "name": id }))
    );
    assert_eq!(again["next_actions"][0]["command"], "munus session");
    let theirs = |key: &str| -> Result<Vec<String>, Failed> {
        let session = place.kept(key)?.ok_or("a session")?;
        Ok(session.unsure.into_iter().map(|kept| kept.id).collect())
    };
    assert!(theirs(KEY)?.contains(&id.to_owned()));
    assert_eq!(theirs("bo")?, [his_id]);
    Ok(())
}

/// Through the client of munus over HTTP, an act whose answer the connection drops answers
/// `unsure`, and `munus again` sends the same bytes, which land.
///
/// Scenario: the client's scripted server, which drops its first connection and answers the
/// second with the act's receipt; a session `ana` at its address, the client making one attempt
/// of each call; `munus send agent/bo --text status`, then `munus again <id>`.
///
/// Expected behavior:
/// - the send answers `unsure` with its id;
/// - `again` prints the receipt of that id;
/// - the server heard the same body twice;
/// - the session keeps nothing of it after.
#[test]
fn a_lost_answer_gives_unsure_and_again_lands() -> Result<(), Failed> {
    let place = Place::new("scripted")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let mut session = place.session(KEY);
    session.server = format!("http://{}", server.address());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let tree = munus_cli::tree_in(world_of(
        &place,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    ))?;

    let sent = answered(&tree, &["send", "agent/bo", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str())
        .ok_or("an id")?
        .to_owned();
    let again = answered(&tree, &["again", &id])?;

    assert_eq!(sent["error"]["reason"], "unsure");
    assert_eq!(again["result"]["id"], id.as_str());
    let (first, second) = (server.heard(), server.heard());
    assert_eq!(first.body, second.body);
    let after = place.kept(KEY)?.ok_or("ana's session")?;
    assert!(after.unsure.iter().all(|kept| kept.id != id));
    Ok(())
}

/// A session that starts anew goes on with what it left unsure, sent again under the new start,
/// so that munus never refuses it for the start its own session replaced; while the answer of a
/// start anew is lost, which may have replaced it, its acts say no hold; and while that of a start
/// presenting an incarnation is, which changes neither, they say the one they did.
///
/// Scenario: in a place, `munus send agent/once --text status`, whose answer the plane loses;
/// `munus register --data data`, then `munus again <id>`; `munus register --data data --role once
/// --incarnation 1`, whose answer it loses, and `munus send agent/bo --text status`; then `munus
/// register --data data --role once`, whose answer it loses, and the same send.
///
/// Expected behavior:
/// - the first send was made under `hold-0` at 1, and is sent again, its id the same, under
///   `hold-1`, which the start was answered with, at 1 too;
/// - the second send says `hold-1` at 1, and the last no hold.
#[test]
fn an_act_left_unsure_goes_on_under_its_session_s_new_start() -> Result<(), Failed> {
    let place = Place::new("goes-on")?;
    let tree = place.tree(&[])?;

    let sent = answered(&tree, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&tree, &["register", "--data", "data"])?;
    let again = answered(&tree, &["again", id])?;
    let status = ["send", "agent/bo", "--text", "status"];
    let rejoin = [
        "register",
        "--data",
        "data",
        "--role",
        "once",
        "--incarnation",
        "1",
    ];
    answered(&tree, &rejoin)?;
    answered(&tree, &status)?;
    answered(&tree, &["register", "--data", "data", "--role", "once"])?;
    answered(&tree, &status)?;

    let under = |hold: &str| json!({ "hold": hold, "incarnation": "1" });
    let given = given(&place)?;
    assert_eq!(given[0]["under"], under("hold-0"));
    let retried: Value = serde_json::from_str(&place.plane.again()[0])?;
    let ids = (&retried["id"], &again["result"]["id"]);
    assert_eq!(ids, (&json!(id), &json!(id)));
    assert_eq!(retried["under"], under("hold-1"));
    let sends: Vec<&Value> = (given.iter()).filter(|act| act["act"] == "send").collect();
    assert_eq!(sends[1]["under"], under("hold-1"));
    assert_eq!(sends.last().ok_or("a send")?.get("under"), None);
    Ok(())
}

/// A start anew goes on only with what its own session left unsure: an act that another session
/// at the key, named by `MUNUS_SESSION`, left unsure stays under that session's start, so that
/// munus refuses it once the new start replaced that one.
///
/// Scenario: at the key `ana`, a session named `a` starts, and its `munus send agent/once --text
/// status` loses its answer; a session named `b` starts at the same key, and sends that act again
/// with `munus again <id>`.
///
/// Expected behavior:
/// - the act is sent again under `a`'s start, `hold-1` at 1.
#[test]
fn a_start_anew_goes_on_with_none_of_another_session_s_unsure_acts() -> Result<(), Failed> {
    let place = Place::new("another-s")?;
    let (a, b) = (
        place.tree(&[(SESSION, Some("a"))])?,
        place.tree(&[(SESSION, Some("b"))])?,
    );

    answered(&a, &["register", "--data", "data"])?;
    let sent = answered(&a, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&b, &["register", "--data", "data"])?;
    answered(&b, &["again", id])?;

    let retried: Value = serde_json::from_str(&place.plane.again()[0])?;
    assert_eq!(
        retried["under"],
        json!({ "hold": "hold-1", "incarnation": "1" })
    );
    Ok(())
}

/// A start whose take's answer was lost keeps its retry, with the session it begins, and `munus
/// again` begins it.
///
/// Scenario: in a place, `munus register --data data --key cy --role once`, whose take's first
/// answer the plane loses; then `munus again <id>` where `MUNUS_KEY` is `cy`, and `munus session
/// --key cy`.
///
/// Expected behavior:
/// - the start answers `unsure` with its id, and the file at `cy` keeps it, with no hold yet;
/// - `again` prints the take's receipt;
/// - the session at `cy` then holds the seat `once/cy` and a hold, and keeps nothing.
#[test]
fn a_start_left_unsure_keeps_its_retry_and_again_begins_it() -> Result<(), Failed> {
    let place = Place::new("start")?;
    let tree = place.tree(&[])?;

    let started = answered(
        &tree,
        &[
            "register", "--data", "data", "--key", "cy", "--role", "once",
        ],
    )?;
    let id = (started["error"]["details"]["id"].as_str())
        .ok_or("an id")?
        .to_owned();
    let pending = place.kept("cy")?.ok_or("cy's file")?;
    let again = answered(&place.tree(&[("MUNUS_KEY", Some("cy"))])?, &["again", &id])?;
    let shown = answered(&tree, &["session", "--key", "cy"])?;

    assert_eq!(started["error"]["reason"], "unsure");
    let pending_ids: Vec<String> = pending.unsure.iter().map(|kept| kept.id.clone()).collect();
    assert_eq!((pending.hold, pending_ids), (None, vec![id.clone()]));
    assert_eq!(again["result"]["id"], id.as_str());
    assert_eq!(
        (
            &shown["result"]["session"]["seat"],
            &shown["result"]["session"]["unsure"]
        ),
        (&json!("once/cy"), &json!([]))
    );
    assert!(place.kept("cy")?.ok_or("cy's session")?.hold.is_some());
    Ok(())
}

/// What only a session's world gives, each before the leaf calls anything: no session at the key,
/// a token the leaf cannot read, and a worktree's name at which no session can be kept, which is
/// `key_unusable`, never a setting to fix.
///
/// Scenario: `munus send agent/bo --text status` where `MUNUS_KEY` names `nobody`; where `ana`'s
/// data directory holds no token; and, with `MUNUS_KEY` unset, in a worktree named by 26 `€`;
/// `munus register --data data` in that worktree too.
///
/// Expected behavior:
/// - the send answers `no_session` with the key `nobody`, then `token_unreadable` with the token's
///   path, cut to the bound of what a refusal echoes, then `key_unusable` with the worktree's
///   name, and so does `register`;
/// - the plane is given no act.
#[test]
fn each_act_leaf_answers_what_only_its_world_gives() -> Result<(), Failed> {
    let place = Place::new("world")?;
    let line = ["send", "agent/bo", "--text", "status"];
    let worktree = place.root().join("€".repeat(26));
    std::fs::create_dir_all(worktree.join(".git"))?;

    let nobody = answered(&place.tree(&[("MUNUS_KEY", Some("nobody"))])?, &line)?;
    std::fs::rename(
        place.root().join("data/token"),
        place.root().join("token.moved"),
    )?;
    let unreadable = answered(&place.tree(&[])?, &line)?;
    let state = place.state();
    let within = munus_cli::tree_in(World::new(
        move |name| (name == STATE_DIR).then(|| state.clone().into_os_string()),
        Some(worktree),
        SystemRandom,
        SystemPlane::default(),
    ))?;
    let unusable = [
        answered(&within, &line)?,
        answered(&within, &["register", "--data", "data"])?,
    ];

    let key = "€".repeat(26);
    assert_eq!(
        refused(&nobody),
        (json!("no_session"), json!({ "key": "nobody" }))
    );
    let path = place.root().join("data/token");
    let (reason, details) = refused(&unreadable);
    let shown = details["path"].as_str().ok_or("a path")?;
    assert_eq!(reason, "token_unreadable");
    assert!(
        path.to_string_lossy()
            .starts_with(shown.trim_end_matches('…')),
        "{shown}"
    );
    for line in &unusable {
        assert_eq!(
            refused(line),
            (json!("key_unusable"), json!({ "key": key }))
        );
    }
    assert_eq!(place.plane.given(), Vec::<String>::new());
    Ok(())
}

/// A start reaches the space its line names, else `MUNUS_SPACE`, else the profile's `space`,
/// else the server's default, as the profile's other keys are read; and a profile's `space` it
/// cannot take refuses the start, naming the key.
///
/// Scenario: in a place whose profile file says `space = "kit"`, `munus register --data data` with
/// nothing more, then with `MUNUS_SPACE=eng`, then with that and `--space ops`; then with no
/// profile; then with a profile whose `space` is empty.
///
/// Expected behavior:
/// - the starts reach `kit`, `eng`, `ops` and `dev`, each as its result says;
/// - the last is refused `invalid_setting`, saying what `space` takes, before any act.
#[test]
fn a_start_reaches_the_space_its_line_its_variable_or_its_profile_names() -> Result<(), Failed> {
    let place = Place::new("space")?;
    let profile = place.root().join("profile.toml");
    std::fs::write(&profile, "space = \"kit\"\n")?;
    let named = profile.to_string_lossy().into_owned();
    let start = ["register", "--data", "data"];
    let reached = |variables: &[(&str, Option<&str>)], more: &[&str]| -> Result<Value, Failed> {
        let line = answered(&place.tree(variables)?, &[&start[..], more].concat())?;
        Ok(line["result"]["register"]["space"].clone())
    };
    let with_profile = [("MUNUS_PROFILE", Some(named.as_str()))];
    let with_variable = [
        ("MUNUS_PROFILE", Some(named.as_str())),
        ("MUNUS_SPACE", Some("eng")),
    ];

    let spaces = [
        reached(&with_profile, &[])?,
        reached(&with_variable, &[])?,
        reached(&with_variable, &["--space", "ops"])?,
        reached(&[], &[])?,
    ];
    std::fs::write(&profile, "space = \"\"\n")?;
    let given_before = given(&place)?.len();
    let refused = answered(&place.tree(&with_profile)?, &start)?;

    assert_eq!(
        spaces,
        [json!("kit"), json!("eng"), json!("ops"), json!("dev")]
    );
    assert_eq!(refused["error"]["reason"], "invalid_setting", "{refused}");
    let expected = refused["error"]["details"]["expected"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(expected, "a text of 1 to 128 characters", "{refused}");
    assert_eq!(given(&place)?.len(), given_before, "{refused}");
    Ok(())
}
