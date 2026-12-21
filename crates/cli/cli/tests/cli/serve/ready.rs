// SPDX-License-Identifier: Apache-2.0
//! What a server's ready line offers next: the start of a session at that server, which runs as
//! printed, where the server keeps its token in a data directory; and, where it keeps it nowhere,
//! the help of `serve` and what an agent at the command line can do, the move first.

use munus_cli::serve::{Event, Ready, Serve, Token};
use serde_json::{Map, Value, json};

use crate::census::words_of;
use crate::planted::Failed;
use crate::sessions::{Place, TOKEN, answered};

/// Returns the next actions of `server.ready` for the start that `args` give, with `token`,
/// listening at `port`.
fn offered(args: &Value, token: &str, port: u16) -> Result<Value, Failed> {
    let token = Token::read(token).ok_or("a token")?;
    let args: Map<String, Value> = serde_json::from_value(args.clone())?;
    let serve = Serve::read(&args, |_| Ok(token.clone()))?;
    let ready = Event::Ready(Ready::new(&serve, port, Some(port + 1))).value();
    Ok(ready.get("next_actions").cloned().unwrap_or(Value::Null))
}

/// The ready line of a server that keeps its token in a data directory offers the start of a
/// session at that server, which, run as printed, starts one there.
///
/// Scenario: a place of the test's own, whose data directory keeps a token and whose shell sets
/// `MUNUS_KEY` to `walk`; `server.ready` for a start on that directory, given by its whole path,
/// with `--port 0`, in the space `kit`, that listens at the port the system chose, `7117`, where
/// the place's plane answers; its one next action, read as a shell reads it, then run as it stands
/// in the place.
///
/// Expected behavior:
/// - the ready line offers, asserted whole, `munus register --data <the directory> --port 7117
///   --space kit`, described `Start a session at this server`: the port it listens at, not `0`;
/// - run as printed, it starts the session `walk`, at `agent/walk`, at `http://127.0.0.1:7117`,
///   in the space `kit`.
#[test]
fn a_kept_server_s_ready_line_offers_a_start_that_runs_as_printed() -> Result<(), Failed> {
    let place = Place::new("ready-kept")?;
    let data = place.root().join("data").to_string_lossy().into_owned();
    let args = json!({ "data": data, "port": 0, "space": "kit" });

    let next = offered(&args, TOKEN, 7_117)?;
    let command = format!("munus register --data {data} --port 7117 --space kit");
    assert_eq!(
        next,
        json!([{ "command": command, "description": "Start a session at this server" }])
    );
    let words = words_of(&command).ok_or("a line")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let started = answered(&place.tree(&[("MUNUS_KEY", Some("walk"))])?, &words)?;
    let register = &started["result"]["register"];

    assert_eq!(
        (
            &register["key"],
            &register["seat"],
            &register["server"],
            &register["space"]
        ),
        (
            &json!("walk"),
            &json!("agent/walk"),
            &json!("http://127.0.0.1:7117"),
            &json!("kit")
        ),
        "{started}"
    );
    Ok(())
}

/// The ready line of a server that keeps its token nowhere offers the help of `serve`, which
/// shows `--data`, and says what to do to act from the command line, then why.
///
/// Scenario: `server.ready` for a start with no option, which keeps what it serves in memory,
/// listening at `7117`; its one next action, run as it stands.
///
/// Expected behavior:
/// - the ready line offers, asserted whole, `munus serve --help`, described `Start the server
///   again with `--data <dir>` to act from the command line: a session's start reads the token
///   kept there, and this server keeps its token nowhere, so no `munus register` reaches it`;
/// - run as printed, it shows the leaf `serve`, whose options hold `--data`.
#[test]
fn an_unkept_server_s_ready_line_offers_the_help_that_shows_data() -> Result<(), Failed> {
    let next = offered(&json!({}), "dev_0123456789abcdef0123456789abcdef", 7_117)?;

    assert_eq!(
        next,
        json!([{
            "command": "munus serve --help",
            "description": "Start the server again with `--data <dir>` to act from the command line: a session's start reads the token kept there, and this server keeps its token nowhere, so no `munus register` reaches it",
        }])
    );
    let place = Place::new("ready-unkept")?;
    let shown = answered(&place.tree(&[])?, &["serve", "--help"])?;
    let options = &shown["result"]["leaf"]["parameters"]["properties"];
    assert!(options.get("data").is_some(), "{shown}");
    Ok(())
}
