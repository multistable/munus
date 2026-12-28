// SPDX-License-Identifier: Apache-2.0
//! A development server with no data directory, found by its port: a command that names no server
//! looks at the default port, one with `--port` alone at that port, for the token such a server
//! keeps in the user's state directory. The token here is put in the test's own state directory,
//! and the plane is a stand-in, so that no test binds a port or reads the user's own state.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::{Failed, Place, TOKEN, answered};

/// The five leaves that take a server, each with the words it needs beside one.
const LEAVES: [&[&str]; 5] = [
    &["register", "--role", "agent"],
    &["rule", "agent"],
    &["redrive", "task-1", "--owner", "owner"],
    &["doctor"],
    &[
        "front",
        "https://agents.example/card",
        "--role",
        "agent",
        "--state",
        "s",
        "--agent-token",
        "agent.token",
    ],
];

/// Returns the file that keeps the token of a server with no data directory at `port`, in
/// `place`'s state directory, its directory made.
fn at(place: &Place, port: u16) -> Result<PathBuf, Failed> {
    let directory = place.state().join(format!("servers/127.0.0.1-{port}"));
    fs::create_dir_all(&directory)?;
    Ok(directory.join("token"))
}

/// Writes `text` to `file` with the mode `bits`.
fn file(file: &Path, text: &str, bits: u32) -> Result<(), Failed> {
    fs::write(file, text)?;
    fs::set_permissions(file, fs::Permissions::from_mode(bits))?;
    Ok(())
}

/// Keeps [`TOKEN`] for a server with no data directory at `port` in `place`'s state directory.
fn keeps(place: &Place, port: u16) -> Result<(), Failed> {
    file(&at(place, port)?, TOKEN, 0o600)
}

/// Returns the address that `output` says its leaf called: the start's, that of a server that does
/// not answer, or the one `doctor` found none at; null where it says none, as an act answered.
fn called(output: &Value) -> Value {
    let pointers = [
        "/result/register/server",
        "/result/front/server",
        "/error/details/server",
        "/result/doctor/checks/1/message",
    ];
    (pointers.iter())
        .find_map(|pointer| output.pointer(pointer))
        .cloned()
        .unwrap_or(Value::Null)
}

/// A line that names no server reaches the one with no data directory at the default port.
///
/// Scenario: a place whose state directory keeps a token for port 7117, where its plane answers;
/// each of the five leaves that take a server, naming none; then `munus session` at the key.
///
/// Expected behavior:
/// - each succeeds, `register` and `front` at `http://127.0.0.1:7117`, and `doctor` reads all ten
///   checks `ok`;
/// - no output holds the token.
#[test]
fn a_line_that_names_no_server_reaches_the_default_port_s() -> Result<(), Failed> {
    let place = Place::new("bare-default")?;
    keeps(&place, 7117)?;
    let tree = place.tree(&[])?;

    for words in LEAVES {
        let output = answered(&tree, words)?;
        assert_eq!(output["ok"], true, "{output}");
        assert!(!output.to_string().contains(TOKEN), "{words:?}");
        match words.first() {
            Some(&"register" | &"front") => {
                assert_eq!(called(&output), "http://127.0.0.1:7117", "{output}");
            }
            Some(&"doctor") => {
                assert_eq!(output["result"]["doctor"]["healthy"], true, "{output}");
            }
            _ => {}
        }
    }
    Ok(())
}

/// A line that names no server is `not_running` where a token is kept for the default port and no
/// server answers there: the token stays once its server stops.
///
/// Scenario: a place whose state directory keeps a token for port 7117; each of the four leaves
/// that act there, naming no server, at a role or a task for which its plane is as one that no
/// server answers.
///
/// Expected behavior:
/// - each is `not_running` at `http://127.0.0.1:7117`, never `no_server`.
#[test]
fn a_line_that_names_no_server_is_not_running_where_none_answers() -> Result<(), Failed> {
    let place = Place::new("bare-stopped")?;
    keeps(&place, 7117)?;
    let tree = place.tree(&[])?;

    for words in LEAVES.into_iter().filter(|words| *words != ["doctor"]) {
        let line: Vec<&str> = (words.iter())
            .map(|word| match *word {
                "agent" => "gone",
                "task-1" => "task-gone",
                word => word,
            })
            .collect();
        let output = answered(&tree, &line)?;
        assert_eq!(output["error"]["reason"], "not_running", "{output}");
        assert_eq!(called(&output), "http://127.0.0.1:7117", "{output}");
    }
    Ok(())
}

/// `--port` alone names the server on this machine at that port, whatever server `MUNUS_SERVER` or
/// the profile names, and its token is the one kept for that port.
///
/// Scenario: a place whose state directory keeps a token for port 4242 alone, where its plane does
/// not answer; each of the five leaves with `--port 4242`, with no server named elsewhere, with
/// `MUNUS_SERVER`, and with a profile that names the `server` its plane answers at.
///
/// Expected behavior:
/// - each is `not_running` at `http://127.0.0.1:4242`, and `doctor` finds no server answers there:
///   none calls the served munus.
#[test]
fn a_port_alone_wins_over_the_shell_and_the_profile() -> Result<(), Failed> {
    let place = Place::new("bare-port")?;
    keeps(&place, 4242)?;
    let config = place.root().join("config/munus");
    fs::create_dir_all(&config)?;
    fs::write(
        config.join("profile.toml"),
        "server = \"http://127.0.0.1:7117\"\n",
    )?;
    let config = place.root().join("config").to_string_lossy().into_owned();
    let served = ("MUNUS_SERVER", Some("http://127.0.0.1:7117"));
    let token = ("MUNUS_TOKEN", Some("a-credential"));

    for variables in [
        vec![],
        vec![served, token],
        vec![("XDG_CONFIG_HOME", Some(config.as_str())), token],
    ] {
        let tree = place.tree(&variables)?;
        for words in LEAVES {
            let line = [words, &["--port", "4242"]].concat();
            let output = answered(&tree, &line)?;
            if words == ["doctor"] {
                assert_eq!(
                    called(&output),
                    "No server answers at http://127.0.0.1:4242.",
                    "{output}"
                );
            } else {
                assert_eq!(output["error"]["reason"], "not_running", "{output}");
                assert_eq!(called(&output), "http://127.0.0.1:4242", "{output}");
            }
        }
    }
    Ok(())
}

/// A server that the line, `MUNUS_SERVER` or the profile names is reached, whatever is kept for the
/// default port.
///
/// Scenario: a place whose state directory keeps a token for port 7117, where its plane answers;
/// `munus register --role agent` with `--server`, with `MUNUS_SERVER` and with a profile's
/// `server`, each naming `http://127.0.0.1:4242`, where nothing answers, and a credential.
///
/// Expected behavior:
/// - each is `not_running` at `http://127.0.0.1:4242`.
#[test]
fn a_named_server_wins_over_the_one_kept_for_the_default_port() -> Result<(), Failed> {
    let place = Place::new("bare-named")?;
    keeps(&place, 7117)?;
    let config = place.root().join("config/munus");
    fs::create_dir_all(&config)?;
    let url = "http://127.0.0.1:4242";
    fs::write(config.join("profile.toml"), format!("server = \"{url}\"\n"))?;
    let config = place.root().join("config").to_string_lossy().into_owned();
    let start = ["register", "--role", "agent"];
    let token = ("MUNUS_TOKEN", Some("a-credential"));

    for (variables, words) in [
        (vec![token], [&start[..], &["--server", url]].concat()),
        (vec![token, ("MUNUS_SERVER", Some(url))], start.to_vec()),
        (
            vec![token, ("XDG_CONFIG_HOME", Some(config.as_str()))],
            start.to_vec(),
        ),
    ] {
        let output = answered(&place.tree(&variables)?, &words)?;
        assert_eq!(output["error"]["reason"], "not_running", "{output}");
        assert_eq!(called(&output), url, "{output}");
    }
    Ok(())
}

/// Where no token is kept for the port, a line that names no server is refused `no_server`, with
/// `--port` as without, `MUNUS_SERVER` set or not; what is there and is no token that this user can
/// use is refused `token_unreadable`, with its path, but by `doctor`, whose `credential` says it.
///
/// Scenario: places that keep nothing, a token open to the group, a text that is no token, and a
/// directory in the token's place, each for port 7117; each of the five leaves with nothing named,
/// and with `--port 7117` beside a `MUNUS_SERVER`.
///
/// Expected behavior:
/// - with nothing kept, each line is refused `no_server`;
/// - with each other, `token_unreadable` with the path of what is there, cut as a refusal cuts one, and `doctor` fails
///   `credential`, saying to remove it by its whole path;
/// - what is there is left as it was.
#[test]
fn what_is_kept_for_the_port_says_the_refusal() -> Result<(), Failed> {
    type Lay = fn(&Place) -> Result<(), Failed>;
    let unusable: [(&str, Lay); 3] = [
        ("open", |place| file(&at(place, 7117)?, TOKEN, 0o640)),
        ("spoilt", |place| file(&at(place, 7117)?, "no token", 0o600)),
        ("directory", |place| Ok(fs::create_dir(at(place, 7117)?)?)),
    ];
    let served = [
        ("MUNUS_SERVER", Some("http://127.0.0.1:4242")),
        ("MUNUS_TOKEN", Some("a-credential")),
    ];
    let lines = |place: &Place| -> Result<Vec<Value>, Failed> {
        let mut given = Vec::new();
        for words in LEAVES {
            given.push(answered(&place.tree(&[])?, words)?);
            let line = [words, &["--port", "7117"]].concat();
            given.push(answered(&place.tree(&served)?, &line)?);
        }
        Ok(given)
    };

    for output in lines(&Place::new("bare-none")?)? {
        assert_eq!(output["error"]["reason"], "no_server", "{output}");
    }
    for (name, lay) in unusable {
        let place = Place::new(&format!("bare-{name}"))?;
        lay(&place)?;
        let path = at(&place, 7117)?.to_string_lossy().into_owned();
        for output in lines(&place)? {
            if output["command"] == "doctor" {
                let credential = &output["result"]["doctor"]["checks"][3];
                assert_eq!(
                    (
                        &credential["state"],
                        &credential["message"],
                        &credential["fix"]
                    ),
                    (
                        &json!("failed"),
                        &json!("What is kept for this address is no token that this user can use."),
                        &json!(format!(
                            "Remove the file `{path}` and start the server again, which keeps a new one there; where that does not mend it, start it at another `--port`."
                        )),
                    ),
                    "{name}: {output}"
                );
            } else {
                assert_eq!(output["error"]["reason"], "token_unreadable", "{output}");
                let told = output["error"]["details"]["path"].as_str();
                let told = told.ok_or("a path")?.trim_end_matches('…');
                assert!(path.starts_with(told), "{name}: {output}");
            }
        }
        assert!(fs::symlink_metadata(&path).is_ok(), "{name}");
    }
    Ok(())
}

/// Where no server answers at the address, `doctor` offers the start of one with no data directory
/// there, never that of a folder.
///
/// Scenario: a place whose state directory keeps a token for port 4242, where nothing answers;
/// `munus doctor --port 4242 --space kit`.
///
/// Expected behavior:
/// - `server` failed, followed by `munus serve --port 4242 --space kit`, described as the start of
///   the server at this address;
/// - `credential` is `ok`: the token is there.
#[test]
fn doctor_offers_the_start_of_the_server_at_the_address() -> Result<(), Failed> {
    let place = Place::new("bare-doctor")?;
    keeps(&place, 4242)?;

    let line = ["doctor", "--port", "4242", "--space", "kit"];
    let output = answered(&place.tree(&[])?, &line)?;

    assert_eq!(
        output["next_actions"],
        json!([{
            "command": "munus serve --port 4242 --space kit",
            "description": "Start the development server at this address",
        }]),
        "{output}"
    );
    let checks = &output["result"]["doctor"]["checks"];
    assert_eq!(checks[1]["state"], "failed", "{output}");
    assert_eq!(checks[3]["state"], "ok", "{output}");
    Ok(())
}
