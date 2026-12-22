// SPDX-License-Identifier: Apache-2.0
//! A session an earlier release kept for a server whose host this release does not take: every
//! leaf at its key refuses it `server_not_plain` and calls no server; a start that names a plain
//! server replaces it, giving up the act it kept for the old spelling and naming it.

use munus_cli::session::Sessions;
use munus_cli::{Settings, SystemClock, SystemPlane, SystemRandom, World};
use serde_json::Value;

use super::acts::scripted::{Scripted, Step};
use super::{Failed, KEPT, KEY, Place, answered, kept};

/// Returns the world of `place` whose plane is the client of munus, trying each call once, with
/// `MUNUS_KEY` set to `ana` and no server named anywhere.
fn calling(place: &Place) -> World {
    let state = place.state();
    World::new(
        move |name| match name {
            munus_cli::session::STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    )
}

/// An earlier release's session at `ana` kept for `server`: the session's file as that release
/// wrote it, its server and the retry of the one act it keeps, a send to `agent/bo` under the id
/// `KEPT`'s first, naming `server`.
fn kept_at(place: &Place, server: &str) -> Result<String, Failed> {
    let mut file = place.session(KEY).value();
    let mut act = kept(KEPT[0].0, KEPT[0].1)?.value();
    *act.pointer_mut("/retry/server").ok_or("a retry's server")? = Value::from(server);
    let fields = file.as_object_mut().ok_or("a session")?;
    fields.insert("server".to_owned(), Value::from(server));
    fields.insert("unsure".to_owned(), Value::from(vec![act]));
    let text = format!("{file}\n");
    std::fs::write(Sessions::of(&place.state()).file(KEY), &text)?;
    Ok(text)
}

/// A session an earlier release kept for a server whose host is not plain refuses every leaf at
/// its key, calling no server, until a start names a plain one, which gives up the act it kept and
/// names it.
///
/// Scenario: a scripted server on `127.0.0.1:<port>`, which would answer a receipt; the session
/// `ana`, as an earlier release kept it for `http://127.1:<port>`, the same address written short,
/// keeping one send to `agent/bo` for that spelling. Through the client of munus, `munus session`,
/// `munus send agent/bo --text status`, `munus again` of the kept act, `munus register` naming no
/// server, and `munus register --server http://127.1:<port>`; then, through the test's plane,
/// `munus register --data data`, then `munus session`.
///
/// Expected behavior:
/// - each of the five is refused `server_not_plain`, exit class 2, its details the key `ana` and
///   the server `http://127.1:<port>`, and offers `munus register --server <server>`;
/// - the file is as the earlier release wrote it, and the scripted server took no connection;
/// - the start answers the session at `hold-1` and `http://127.0.0.1:7117`, `given_up` the kept act
///   by its id and its line; the file holds that session, nothing unsure and nothing stranded;
/// - `munus session` then reads it; the scripted server still took no connection.
#[test]
fn a_session_kept_for_a_host_not_plain_is_refused_until_a_start_gives_up_its_act()
-> Result<(), Failed> {
    let place = Place::new("stranded")?;
    let scripted = Scripted::start(vec![Step::Receipt]);
    let server = format!("http://127.1:{}", scripted.address().port());
    let written = kept_at(&place, &server)?;
    let tree = munus_cli::tree_in(calling(&place))?;
    let lines = [
        vec!["session"],
        vec!["send", "agent/bo", "--text", "status"],
        vec!["again", KEPT[0].0],
        vec!["register"],
        vec!["register", "--server", &server],
    ];

    let refused = (lines.iter())
        .map(|words| {
            let line: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            let answered = munus_cli::answer(&tree, &line, &Settings::default(), &SystemClock)?;
            let output: Value = serde_json::from_str(&answered.output().line()?)?;
            Ok((output, answered.output().exit_class().number()))
        })
        .collect::<Result<Vec<_>, Failed>>()?;
    let after = std::fs::read_to_string(Sessions::of(&place.state()).file(KEY))?;
    let taken = scripted.taken();
    let started = answered(&place.tree(&[])?, &["register", "--data", "data"])?;
    let begun = place.kept(KEY)?.ok_or("a session at `ana`")?;
    let shown = answered(&place.tree(&[])?, &["session"])?;

    for (output, exit) in &refused {
        assert_eq!(output["error"]["reason"], "server_not_plain", "{output}");
        let details = &output["error"]["details"];
        assert_eq!(
            (&details["key"], &details["server"]),
            (&Value::from(KEY), &Value::from(server.as_str())),
            "{output}"
        );
        assert_eq!(*exit, 2, "{output}");
        let next = &output["next_actions"][0]["command"];
        assert_eq!(next, "munus register --server <server>", "{output}");
    }
    assert_eq!((after, taken), (written, 0));
    let register = &started["result"]["register"];
    assert_eq!(
        (&register["hold"], &register["server"]),
        (
            &Value::from("hold-1"),
            &Value::from("http://127.0.0.1:7117")
        ),
        "{started}"
    );
    let line = kept(KEPT[0].0, KEPT[0].1)?.says;
    assert_eq!(
        register["given_up"],
        serde_json::json!([{ "id": KEPT[0].0, "says": line }]),
        "{started}"
    );
    assert_eq!(
        (
            begun.server.as_str(),
            begun.unsure.len(),
            begun.stranded.len()
        ),
        ("http://127.0.0.1:7117", 0, 0)
    );
    assert_eq!(
        shown["result"]["session"]["server"], "http://127.0.0.1:7117",
        "{shown}"
    );
    assert_eq!(scripted.taken(), 0);
    Ok(())
}
