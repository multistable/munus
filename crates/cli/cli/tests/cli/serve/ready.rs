// SPDX-License-Identifier: Apache-2.0
//! What a server's ready line offers next: the start of a session at that server, which runs as
//! printed, where the server keeps its token, in a data directory or for its address; and, where it
//! keeps it nowhere, the help of `serve` and what an agent at the command line can do, the move
//! first.

use std::path::Path;

use munus_cli::serve::{Event, Ready, Serve, Token};
use serde_json::{Map, Value, json};

use crate::census::words_of;
use crate::planted::Failed;
use crate::sessions::{Place, TOKEN, answered};

/// What the ready line says of the start of a session where the settings declare no role.
const OWN: &str = "Start a session at this server; put your agent's own role in place of `agent`: where the space's owner has declared no role, each agent names its own";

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
/// Scenario: a place of the test's own, whose data directory, named `da ta's` with a space and a
/// quote, keeps a token, and whose shell sets `MUNUS_KEY` to `walk`; `server.ready` for a start on
/// that directory, given by its whole path, with `--port 0`, in the space `kit`, that listens at
/// the port the system chose, `7117`, where the place's plane answers; its one next action, read as
/// a shell reads it, then run as it stands in the place.
///
/// Expected behavior:
/// - the ready line offers, asserted whole, `munus register --role agent --data <the directory>
///   --port 7117 --space kit` alone, the directory in single quotes, its quote written `'\''`,
///   described as a start in which each agent names its own role: the port it listens at, not `0`;
/// - run as printed, it starts the session `walk`, at `agent/walk`, at `http://127.0.0.1:7117`,
///   in the space `kit`.
#[test]
fn a_kept_server_s_ready_line_offers_a_start_that_runs_as_printed() -> Result<(), Failed> {
    let place = Place::new("ready-kept")?;
    let quoted = place.root().join("da ta's");
    std::fs::rename(place.root().join("data"), &quoted)?;
    let data = quoted.to_string_lossy().into_owned();
    let args = json!({ "data": data, "port": 0, "space": "kit" });

    let next = offered(&args, TOKEN, 7_117)?;
    let written = format!("'{}'", data.replace('\'', r"'\''"));
    let command = format!("munus register --role agent --data {written} --port 7117 --space kit");
    assert_eq!(next, json!([{ "command": command, "description": OWN }]));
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

/// The start that a kept server's ready line offers names its data directory whole, so that it
/// runs as printed from a folder other than the one the server was started in.
///
/// Scenario: a place of the test's own, whose data directory keeps a token; `server.ready` for a
/// start on that directory given by a path relative to the folder the server runs in, with
/// `--port 0`, in the space `kit`, listening at `7117`; its one next action, read as a shell reads
/// it, then run in the place from another folder, `elsewhere`, whose shell sets `MUNUS_KEY` to
/// `walk`.
///
/// Expected behavior:
/// - the next action names the data directory by a whole path, which ends with the relative one;
/// - run as printed from `elsewhere`, it starts the session `walk` at `http://127.0.0.1:7117`.
#[test]
fn a_kept_server_s_start_runs_as_printed_from_another_folder() -> Result<(), Failed> {
    let place = Place::new("ready-elsewhere")?;
    let here = std::env::current_dir()?;
    let up = here.components().count().saturating_sub(1);
    let up: std::path::PathBuf = std::iter::repeat_n(std::path::Component::ParentDir, up).collect();
    let root = place.root().join("data");
    let data = up
        .join(root.strip_prefix("/")?)
        .to_string_lossy()
        .into_owned();
    let args = json!({ "data": data, "port": 0, "space": "kit" });

    let next = offered(&args, TOKEN, 7_117)?;
    let command = next[0]["command"].as_str().ok_or("a command")?;
    let words = words_of(command).ok_or("a line")?;
    let named = Path::new(words.get(4).ok_or("a folder")?);
    assert!(named.is_absolute() && named.ends_with(&data), "{command}");
    let elsewhere = place.root().join("elsewhere");
    std::fs::create_dir(&elsewhere)?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let tree = place.tree_from(&elsewhere, &[("MUNUS_KEY", Some("walk"))])?;
    let started = answered(&tree, &words)?;
    let register = &started["result"]["register"];

    assert_eq!(
        (&register["key"], &register["server"]),
        (&json!("walk"), &json!("http://127.0.0.1:7117")),
        "{started}"
    );
    Ok(())
}

/// A kept server's start whose space begins with `-` names it joined to its option, so that it
/// runs as printed; and a data directory given as `-lead` is named whole, so that it begins with
/// `/` and is read as no option.
///
/// Scenario: a place of the test's own, whose data directory keeps a token and whose shell sets
/// `MUNUS_KEY` to `walk`; `server.ready` for a start on that directory in the space `-s`,
/// listening at `7117`, its next action read as a shell reads it, then run as it stands in the
/// place; and `server.ready` for a start on the directory `-lead`, given as it is.
///
/// Expected behavior:
/// - the first offers `munus register --role agent --data <the directory> --port 7117
///   '--space=-s'`, which, run as printed, starts the session `walk` in the space `-s`;
/// - the second names the directory by a whole path, which ends with `-lead`.
#[test]
fn a_kept_server_s_values_that_begin_with_a_dash_run_as_printed() -> Result<(), Failed> {
    let place = Place::new("ready-dash")?;
    let data = place.root().join("data").to_string_lossy().into_owned();
    let args = json!({ "data": data, "port": 0, "space": "-s" });

    let next = offered(&args, TOKEN, 7_117)?;
    let command = next[0]["command"].as_str().ok_or("a command")?;
    assert_eq!(
        command,
        format!("munus register --role agent --data {data} --port 7117 '--space=-s'")
    );
    let words = words_of(command).ok_or("a line")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let started = answered(&place.tree(&[("MUNUS_KEY", Some("walk"))])?, &words)?;
    let register = &started["result"]["register"];
    assert_eq!(
        (&register["key"], &register["space"]),
        (&json!("walk"), &json!("-s")),
        "{started}"
    );
    let lead = offered(&json!({ "data": "-lead", "port": 0 }), TOKEN, 7_117)?;
    let lead = words_of(lead[0]["command"].as_str().ok_or("a command")?).ok_or("a line")?;
    let named = Path::new(lead.get(4).ok_or("a folder")?);

    assert!(named.is_absolute() && named.ends_with("-lead"), "{lead:?}");
    Ok(())
}

/// The ready line of a server with no data directory whose token is kept for its address offers the
/// start of a session by its port, with no folder, which, run as printed, starts one there.
///
/// Scenario: a place whose state directory keeps a token for port 7117, and whose shell sets
/// `MUNUS_KEY` to `walk` and `MUNUS_SERVER` to another server; `server.ready` for a start with no
/// data directory in the space `kit`, its token kept, listening at `7117`; its one next action, run
/// as it stands.
///
/// Expected behavior:
/// - the ready line offers `munus register --role agent --port 7117 --space kit` alone, asserted
///   whole, described as a folder's server describes it;
/// - run as printed, it starts the session at `http://127.0.0.1:7117`, in the space `kit`.
#[test]
fn a_server_found_by_its_port_offers_a_start_that_runs_as_printed() -> Result<(), Failed> {
    let place = Place::new("ready-found")?;
    let kept = place.state().join("servers/127.0.0.1-7117");
    std::fs::create_dir_all(&kept)?;
    std::fs::copy(place.root().join("data/token"), kept.join("token"))?;
    let args: Map<String, Value> = serde_json::from_value(json!({ "space": "kit" }))?;
    let token = Token::read(TOKEN).ok_or("a token")?;
    let serve = Serve::read(&args, |_| Ok(token.clone()))?;

    let ready = Event::Ready(Ready::new(&serve, 7_117, None).found_by_port()).value();

    let command = "munus register --role agent --port 7117 --space kit";
    assert_eq!(
        ready["next_actions"],
        json!([{ "command": command, "description": OWN }])
    );
    let shell = [
        ("MUNUS_KEY", Some("walk")),
        ("MUNUS_SERVER", Some("http://127.0.0.1:1")),
    ];
    let words: Vec<&str> = command.split(' ').skip(1).collect();
    let started = answered(&place.tree(&shell)?, &words)?;
    let register = &started["result"]["register"];
    assert_eq!(
        (&register["server"], &register["space"]),
        (&json!("http://127.0.0.1:7117"), &json!("kit")),
        "{started}"
    );
    Ok(())
}

/// The ready line of a server that keeps its token nowhere offers the help of `serve`, which
/// shows `--data`, and says what to do to act from the command line, with a command that runs,
/// then why; it offers no rule, which no `munus rule --data` could reach.
///
/// Scenario: `server.ready` for a start with `--port 0` alone, which keeps what it serves in memory
/// and its token nowhere, listening at `7117`; its one next action, run as it stands.
///
/// Expected behavior:
/// - the ready line offers, asserted whole, `munus serve --help` alone, described "Start a server
///   that keeps its token, in the background: `munus serve --data data --port 0`; its first line
///   offers the `munus register` that reaches it. This server keeps its token nowhere, so no
///   `munus register` reaches it";
/// - run as printed, it shows the leaf `serve`, whose template, arguments and examples hold
///   `--data`.
#[test]
fn an_unkept_server_s_ready_line_offers_the_help_that_shows_data() -> Result<(), Failed> {
    let next = offered(
        &json!({ "port": 0 }),
        "dev_0123456789abcdef0123456789abcdef",
        7_117,
    )?;

    assert_eq!(
        next,
        json!([{
            "command": "munus serve --help",
            "description": "Start a server that keeps its token, in the background: `munus serve --data data --port 0`; its first line offers the `munus register` that reaches it. This server keeps its token nowhere, so no `munus register` reaches it",
        }])
    );
    let place = Place::new("ready-unkept")?;
    let shown = answered(&place.tree(&[])?, &["serve", "--help"])?;
    let leaf = &shown["result"]["leaf"];
    let template = leaf["template"].as_str().ok_or("a template")?;
    let arguments = leaf["arguments"].as_array().ok_or("a list of arguments")?;
    assert!(template.contains("[--data <data>]"), "{shown}");
    assert!(
        arguments.iter().any(|argument| argument["name"] == "data"),
        "{shown}"
    );
    let examples = leaf["examples"].as_array().ok_or("a list of examples")?;
    assert!(
        examples
            .iter()
            .any(|line| line == "munus serve --data data"),
        "{shown}"
    );
    Ok(())
}

/// A production server's ready line offers nothing next, whatever it keeps: a session's
/// credential there is its issuer's, and no `munus register --data` reaches it.
///
/// Scenario: a place of the test's own; `server.ready` for a production start whose settings, read
/// from a file, keep what it serves in the place's data directory and name one issuer, listening at
/// `7117`.
///
/// Expected behavior:
/// - the start is production's, and keeps its data in a directory;
/// - its ready line has no `next_actions`.
#[test]
fn a_production_server_s_ready_line_offers_nothing_next() -> Result<(), Failed> {
    let place = Place::new("ready-production")?;
    let data = place.root().join("data").to_string_lossy().into_owned();
    let config = place.root().join("production.toml");
    let settings = format!(
        "mode = \"production\"\nowner = \"app:operator:7\"\n[store]\nkind = \"directory\"\ndata = {data:?}\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://platform.example\"\njwks = \"https://platform.example/keys\"\naudience = \"munus\"\nprefix = \"app\"\n"
    );
    std::fs::write(&config, settings)?;
    let args = json!({ "config": config.to_string_lossy() });
    let args: Map<String, Value> = serde_json::from_value(args)?;
    let serve = Serve::read(&args, |_| Err(munus_cli::Error::Json))?;
    let ready = Event::Ready(Ready::new(&serve, 7_117, None)).value();

    assert_eq!(
        (&ready["mode"], &ready["storage"]),
        (&json!("production"), &json!("directory")),
        "{ready:?}"
    );
    assert!(ready.get("next_actions").is_none(), "{ready:?}");
    Ok(())
}

/// A kept server whose settings declare its roles offers a start at the first of them whose seats
/// are its keys, and where they declare roles and none of that kind the help of `register`: a start
/// takes a keyed seat.
///
/// Scenario: a place of the test's own; `server.ready` for a start on its data directory, listening
/// at `7117`, whose settings, read from a file, declare in `charter.roles`: `runner`, then `agent`,
/// each keyed; `desk`, with no scope, and `runner`, keyed; `desk` alone; and no role, a limit alone.
///
/// Expected behavior:
/// - each ready line names its charter;
/// - the first offers one next action, a start at `agent`, the first in the order of their names,
///   and the second one at `runner`, each described `Start a session at this server`;
/// - the third offers `munus register --help` alone, described `See how a session starts at this
///   server`, which, run as printed, shows the leaf `register`;
/// - the last offers the start that a server with no charter does, each agent naming its own role.
#[test]
fn a_chartered_server_s_ready_line_offers_a_start_at_its_first_keyed_role_or_the_help()
-> Result<(), Failed> {
    let role = |name: &str, scope: &str| {
        format!(
            "[[charter.roles]]\nname = \"{name}\"\nmatch = \"exact\"\nlease = \"none\"\nscope = \"{scope}\"\neligible = \"any\"\n"
        )
    };
    let started = "Start a session at this server";
    let cases = [
        (
            role("runner", "key") + &role("agent", "key"),
            Some(("agent", started)),
        ),
        (
            role("desk", "none") + &role("runner", "key"),
            Some(("runner", started)),
        ),
        (role("desk", "none"), None),
        (
            "[charter.limits]\nrate = \"100/1h\"\n".to_owned(),
            Some(("agent", OWN)),
        ),
    ];
    let place = Place::new("ready-chartered")?;
    let config = place.root().join("chartered.toml");
    let data = place.root().join("data").to_string_lossy().into_owned();
    let token = Token::read(TOKEN).ok_or("a token")?;

    for (settings, offers) in cases {
        std::fs::write(&config, &settings)?;
        let args = json!({ "config": config.to_string_lossy(), "data": data });
        let args: Map<String, Value> = serde_json::from_value(args)?;
        let serve = Serve::read(&args, |_| Ok(token.clone()))?;
        let ready = Event::Ready(Ready::new(&serve, 7_117, None)).value();
        let (command, description) = match offers {
            Some((role, description)) => (
                format!("munus register --role {role} --data {data} --port 7117 --space dev"),
                description,
            ),
            None => (
                "munus register --help".to_owned(),
                "See how a session starts at this server",
            ),
        };

        assert!(ready.get("charter").is_some(), "{ready:?}");
        assert_eq!(
            ready["next_actions"],
            json!([{ "command": command, "description": description }]),
            "{settings}"
        );
    }
    let shown = answered(&place.tree(&[])?, &["register", "--help"])?;
    assert_eq!(shown["result"]["leaf"]["path"], "register", "{shown}");
    Ok(())
}

/// A development server's ready line warns that it takes each caller's word for who it is only where
/// it does, whatever it keeps: one that takes issuers' tokens warns that it is in development alone,
/// and no production server's warns of either, since there a call is let in by an issuer's token.
///
/// Scenario: a place of the test's own; `server.ready`, listening at `7117`, for a start with no
/// option; for one on a data directory; for a development start whose settings, read from a file,
/// have it take one issuer's tokens; and for a production start whose settings, read from a file,
/// name one issuer: serving no A2A, then serving it at an address of `https`, then at one of plain
/// `http`.
///
/// Expected behavior:
/// - the first two warn, asserted whole, "DEVELOPMENT MODE: takes each caller's word for who it is;
///   never expose this server";
/// - the third warns, asserted whole, "DEVELOPMENT MODE: never expose this server";
/// - in production the first two have no warning, and the third warns of plain HTTP alone.
#[test]
fn a_development_server_warns_that_it_takes_each_caller_s_word_where_it_does() -> Result<(), Failed>
{
    let place = Place::new("ready-warning")?;
    let data = place.root().join("data").to_string_lossy().into_owned();
    let config = place.root().join("production.toml");
    let token = Token::read(TOKEN).ok_or("a token")?;
    let warned = |args: Value| -> Result<Option<String>, Failed> {
        let args: Map<String, Value> = serde_json::from_value(args)?;
        let serve = Serve::read(&args, |_| Ok(token.clone()))?;
        let a2a = serve.a2a().map(|a2a| a2a.port);
        let ready = Event::Ready(Ready::new(&serve, 7_117, a2a)).value();
        Ok(ready
            .get("warning")
            .and_then(Value::as_str)
            .map(str::to_owned))
    };
    let issued = |mode: &str, a2a: &str| -> Result<Option<String>, Failed> {
        let settings = format!(
            "mode = {mode:?}\nowner = \"app:operator:7\"\n{a2a}[store]\nkind = \"directory\"\ndata = {data:?}\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://platform.example\"\njwks = \"https://platform.example/keys\"\naudience = \"munus\"\nprefix = \"app\"\n"
        );
        std::fs::write(&config, settings)?;
        warned(json!({ "config": config.to_string_lossy() }))
    };
    let word = "DEVELOPMENT MODE: takes each caller's word for who it is; never expose this server";

    assert_eq!(warned(json!({}))?.as_deref(), Some(word));
    assert_eq!(warned(json!({ "data": data }))?.as_deref(), Some(word));
    assert_eq!(
        issued("development", "")?.as_deref(),
        Some("DEVELOPMENT MODE: never expose this server")
    );
    assert_eq!(issued("production", "")?, None);
    assert_eq!(
        issued(
            "production",
            "[a2a]\nport = 7118\npublic_url = \"https://munus.example\"\n"
        )?,
        None
    );
    let plain = issued(
        "production",
        "[a2a]\nport = 7118\npublic_url = \"http://munus.example\"\n",
    )?;
    assert!(
        (plain.as_deref()).is_some_and(|plain| plain.starts_with("A2A's clients call")),
        "{plain:?}"
    );
    Ok(())
}
