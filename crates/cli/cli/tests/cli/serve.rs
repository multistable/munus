// SPDX-License-Identifier: Apache-2.0
//! The leaf `serve`: its options as a line gives them, held by the reader and
//! the census; its token, kept on a real directory, and reused only from one
//! no other user can change (`kept`), whole however starts race or are cut
//! short (`race`), and what another user's directory, or a volume that fails
//! a step or is full, gives (`files`); its refusals within their bound
//! (`widest`); its events, whose rendering says what their line says; what its ready line offers
//! next (`ready`); its log, which never keeps a teller waiting on its stream (`log`); and the leaves
//! `backup` and `restore`, on the same settings (`backup`, `restore`).

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use munus_cli::serve::{
    ActLanded, ActRefused, Event, Failed as Failing, Failure, Logs as _, Ready, Serve, TaskEnded,
    Token, Why,
};
use munus_cli::{Colour, Form, Log, Settings, SystemClock};
use serde_json::{Map, Value, json};
use wire::{ActName, Content, Detail, Ending, Open, Reason};

use crate::census::{census_of, runs_of};
use crate::planted::Failed;

mod address;
pub mod backup;
mod files;
pub mod kept;
mod log;
mod race;
mod ready;
mod restore;
mod widest;

/// Returns the output of `munus <line>` on the program's tree, as JSON.
fn answered(line: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
    let tree = munus_cli::tree()?;
    let answered = munus_cli::answer(&tree, &words, &Settings::default(), &SystemClock)?;
    Ok(serde_json::to_value(answered.output())?)
}

/// Returns a fresh directory of this test's own, under the build's folder for tests.
fn fresh(name: &str) -> Result<PathBuf, Failed> {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if directory.exists() {
        std::fs::remove_dir_all(&directory)?;
    }
    Ok(directory)
}

/// The census runs every line of `serve` and finds nothing.
///
/// Scenario: in the census's world, whose directory is the test's own, since an example keeps its
/// token in `data`: the census of the leaf `serve` of the program's tree alone, which finds of it
/// what the whole census does, through the outermost writer, `cli::run`: its three examples within
/// their limit and past it, the first under a value of `MUNUS_OUTPUT` that is not understood, its
/// help, the five lines it states will refuse (`--host 0.0.0.0`, `--port 65536`, `--space` given
/// twice, `--data /dev/null`, `--mode production`) and the reader's own refusals made from its
/// declaration.
///
/// Expected behavior:
/// - the census ran at least twelve lines of `serve`;
/// - it finds nothing of `serve`.
#[test]
fn the_census_runs_every_line_of_serve_and_finds_nothing() -> Result<(), Failed> {
    let tree = crate::sessions::census_tree()?;
    let serve = |path: &str| path == "serve";
    let ran = runs_of(&tree, serve).len();
    let found = census_of(&tree, serve);
    assert!(ran >= 12, "{ran}");
    assert_eq!(found, Vec::new());
    Ok(())
}

/// A start reads a relative `--data` from its world's working directory, as every other leaf does.
///
/// Scenario: `munus serve --data data` in a world whose working directory is a place of the test's
/// own, whose `data` keeps a token.
///
/// Expected behavior:
/// - the start gives the token that the place keeps;
/// - it names its directory as the line does, `data`.
#[test]
fn a_relative_directory_is_read_from_the_world_s() -> Result<(), Failed> {
    let place = crate::sessions::Place::new("relative")?;
    let words = ["serve", "--data", "data"].map(str::to_owned);
    let tree = place.tree(&[])?;
    let answered = munus_cli::answer(&tree, &words, &Settings::default(), &SystemClock)?;

    let start = serde_json::to_value(answered.output())?;
    let start = &start["result"]["serve"];
    assert_eq!(start["token"], crate::sessions::TOKEN);
    assert_eq!(start["data"], "data");
    Ok(())
}

/// `serve` lists the reasons of a start that does not come to listen, beside those of its stated
/// lines and the shared ones, and names unprovoked those that no line `cli::run` runs can be
/// made to give.
///
/// Scenario: the leaf `serve` of the program's tree: the reasons it lists, the reasons of the
/// lines it states will refuse, and those it names unprovoked.
///
/// Expected behavior:
/// - it lists, asserted whole and in order, `unknown_option`, `invalid_value`,
///   `invalid_usage`, `data_unusable`, `settings_refused`, `port_taken`, `volume_full`,
///   `store_unopened`, `store_untrusted`, `schema_unmigrated`, `database_refused`,
///   `anchor_unmatched`, `charter_refused`, `limit_refused`, `internal_error`, `timed_out` and
///   `invalid_setting`;
/// - its stated lines give, asserted whole, `unknown_option`, `invalid_value`,
///   `invalid_usage`, `data_unusable` and `settings_refused`;
/// - it names unprovoked, asserted whole, `port_taken`, `volume_full`, `store_unopened`,
///   `store_untrusted`, `schema_unmigrated`, `database_refused`, `anchor_unmatched`,
///   `charter_refused` and `limit_refused`.
#[test]
fn serve_lists_the_reasons_of_a_start_that_does_not_come_to_listen() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let serve = tree.command("serve").ok_or("the tree has `serve`")?;

    let listed: Vec<&str> = serve
        .leaf()
        .errors
        .iter()
        .map(|error| match error.reason() {
            Open::Known(reason) => reason.name(),
            Open::Unknown(name) => name.as_str(),
        })
        .collect();
    let stated: Vec<&str> = serve
        .refusing_lines()
        .iter()
        .map(|(reason, _)| reason.name())
        .collect();
    let unprovoked: Vec<&str> = serve
        .unprovoked_reasons()
        .iter()
        .map(|reason| reason.name())
        .collect();

    assert_eq!(
        listed,
        [
            "unknown_option",
            "invalid_value",
            "invalid_usage",
            "data_unusable",
            "settings_refused",
            "port_taken",
            "volume_full",
            "store_unopened",
            "store_ahead",
            "store_untrusted",
            "schema_unmigrated",
            "database_refused",
            "anchor_unmatched",
            "charter_refused",
            "limit_refused",
            "internal_error",
            "timed_out",
            "invalid_setting"
        ]
    );
    assert_eq!(
        stated,
        [
            "unknown_option",
            "invalid_value",
            "invalid_usage",
            "data_unusable",
            "settings_refused"
        ]
    );
    assert_eq!(
        unprovoked,
        [
            "port_taken",
            "volume_full",
            "store_unopened",
            "store_ahead",
            "store_untrusted",
            "schema_unmigrated",
            "database_refused",
            "anchor_unmatched",
            "charter_refused",
            "limit_refused"
        ]
    );
    Ok(())
}

/// No option widens the address served: a line that names one is refused, and every start
/// is on `127.0.0.1`.
///
/// Scenario: the program's tree; the options that `serve`'s template names; four lines that
/// try to name another address (`--host 0.0.0.0`, `--bind 0.0.0.0`, `--address ::`,
/// `--listen 0.0.0.0:7117`); and two lines that start, with no option and with `--port 0`.
///
/// Expected behavior:
/// - the template's options are, asserted whole, `--config`, `--mode`, `--data`, `--port`,
///   `--clock`, `--space` and `--owner`, none of which names an address: the settings name it,
///   and development refuses any but `127.0.0.1`;
/// - each line that names an address is refused `unknown_option`, exit class 2;
/// - each start's API is `http://127.0.0.1:7117` and `http://127.0.0.1:0`.
#[test]
fn no_option_widens_the_address_and_every_start_is_on_the_loopback_address() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let serve = tree.command("serve").ok_or("the tree has `serve`")?;
    let options: Vec<&str> = serve
        .leaf()
        .template
        .as_str()
        .split_whitespace()
        .map(|word| word.trim_matches(['[', ']']))
        .filter(|word| word.starts_with("--"))
        .collect();
    assert_eq!(
        options,
        [
            "--config", "--mode", "--data", "--port", "--clock", "--space", "--owner"
        ]
    );
    for widened in [
        ["serve", "--host", "0.0.0.0"],
        ["serve", "--bind", "0.0.0.0"],
        ["serve", "--address", "::"],
        ["serve", "--listen", "0.0.0.0:7117"],
    ] {
        let line = answered(&widened)?;
        assert_eq!(
            (&line["error"]["reason"], &line["error"]["code"]),
            (&json!("unknown_option"), &json!("usage")),
            "{widened:?}"
        );
    }
    assert_eq!(
        answered(&["serve"])?["result"]["serve"]["api"],
        "http://127.0.0.1:7117"
    );
    assert_eq!(
        answered(&["serve", "--port", "0"])?["result"]["serve"]["api"],
        "http://127.0.0.1:0"
    );
    Ok(())
}

/// A port past its range, or not a whole number, is refused with what the option takes.
///
/// Scenario: the program's tree and the lines `serve --port=65536`, `serve --port=-1` and
/// `serve --port=x`, each value given after `=` so that `-1` is read as a value; then
/// `serve --port 65535`.
///
/// Expected behavior:
/// - each of the three is refused `invalid_value`, its details asserted whole: the option
///   `--port`, the value given and the expected `a whole number from 0 to 65535`;
/// - `--port 65535` starts on `http://127.0.0.1:65535`.
#[test]
fn a_port_past_its_range_or_not_a_number_is_refused_with_what_the_option_takes()
-> Result<(), Failed> {
    for given in ["65536", "-1", "x"] {
        let line = answered(&["serve", &format!("--port={given}")])?;
        assert_eq!(line["error"]["reason"], "invalid_value", "{given}");
        assert_eq!(
            line["error"]["details"],
            json!({ "option": "--port", "value": given, "expected": "a whole number from 0 to 65535" })
        );
    }
    assert_eq!(
        answered(&["serve", "--port", "65535"])?["result"]["serve"]["api"],
        "http://127.0.0.1:65535"
    );
    Ok(())
}

/// The held clock is taken in development, the only mode, and a clock that is neither is
/// refused.
///
/// Scenario: the program's tree and the lines `serve --clock held`, `serve`, and
/// `serve --clock fast`.
///
/// Expected behavior:
/// - `--clock held` starts in the mode `development` with the clock `held`;
/// - with no `--clock`, the clock is `system`;
/// - `--clock fast` is refused `invalid_value`, expecting `` one of `system`, `held` ``.
#[test]
fn the_held_clock_is_taken_in_development_and_another_clock_is_refused() -> Result<(), Failed> {
    let held = answered(&["serve", "--clock", "held"])?;
    assert_eq!(
        (
            &held["result"]["serve"]["mode"],
            &held["result"]["serve"]["clock"]
        ),
        (&json!("development"), &json!("held"))
    );
    assert_eq!(answered(&["serve"])?["result"]["serve"]["clock"], "system");
    let fast = answered(&["serve", "--clock", "fast"])?;
    assert_eq!(
        (
            &fast["error"]["reason"],
            &fast["error"]["details"]["expected"]
        ),
        (&json!("invalid_value"), &json!("one of `system`, `held`"))
    );
    Ok(())
}

/// A serve serves one space: a second `--space` is refused, and one names the space served.
///
/// Scenario: the program's tree and the lines `serve --space dev --space eng` and
/// `serve --space eng --owner ana`.
///
/// Expected behavior:
/// - the first is refused `invalid_usage`, with `args` absent, as a line the reader refuses;
/// - the second starts the space `eng`, owned by `ana`.
#[test]
fn a_serve_serves_one_space_and_a_second_space_is_refused() -> Result<(), Failed> {
    let twice = answered(&["serve", "--space", "dev", "--space", "eng"])?;
    assert_eq!(
        (&twice["error"]["reason"], twice.get("args")),
        (&json!("invalid_usage"), None)
    );
    let one = answered(&["serve", "--space", "eng", "--owner", "ana"])?;
    assert_eq!(
        (
            &one["result"]["serve"]["space"],
            &one["result"]["serve"]["owner"]
        ),
        (&json!("eng"), &json!("ana"))
    );
    Ok(())
}

/// A start on a directory keeps its token there with the mode `0600`, and a second start
/// gives the same token.
///
/// Scenario: a directory of the test's own that does not exist, given twice as `--data` to
/// `serve` on the program's tree, under the system's clock; then the file `token` in it.
///
/// Expected behavior:
/// - each start's storage is `directory`, with that directory as its `data`;
/// - both starts give the same token, of the form `dev_` and 32 hexadecimal digits;
/// - the file `token` holds that token and a newline, asserted whole;
/// - its mode is `0600`, and the directory's `0700`.
#[test]
fn a_start_on_a_directory_keeps_its_token_with_mode_0600_and_gives_it_again() -> Result<(), Failed>
{
    use std::os::unix::fs::PermissionsExt as _;

    let directory = fresh("serve-kept")?;
    let data = directory
        .to_str()
        .ok_or("a path of the build's folder in UTF-8")?;
    let first = answered(&["serve", "--data", data])?;
    let again = answered(&["serve", "--data", data])?;
    let started = &first["result"]["serve"];
    assert_eq!(
        (&started["storage"], &started["data"]),
        (&json!("directory"), &json!(data))
    );
    let token = started["token"].as_str().ok_or("a token")?;
    assert!(Token::read(token).is_some(), "{token}");
    assert_eq!(again["result"]["serve"]["token"], token);
    let file = directory.join("token");
    assert_eq!(std::fs::read_to_string(&file)?, format!("{token}\n"));
    let mode = |path: &std::path::Path| -> Result<u32, Failed> {
        Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
    };
    assert_eq!((mode(&file)?, mode(&directory)?), (0o600, 0o700));
    Ok(())
}

/// A token's file that holds no token is refused as a data directory the start cannot serve,
/// and nothing overwrites it.
///
/// Scenario: three directories of the test's own, of the mode `0700`, each given as `--data`
/// to `serve` through the outermost writer, whose file `token`, of the mode `0600`, holds no
/// token: `secret`; nothing; and the first eight characters of a token, as a start that wrote
/// one in place would leave where it was cut short. What varies is the text.
///
/// Expected behavior:
/// - each start exits with the class 1;
/// - its line is, asserted whole, the refusal `data_unusable` of `serve` with the code `generic`,
///   who can clear it, `operator`, the directory as its `args`, its message, its `cause` alone as its details, its fix, that the directory is kept, and one
///   next action, `munus serve --help`;
/// - its note, asserted whole, says that the start did not start, that the file holds no
///   development token, and that removing it lets the start make one;
/// - the file still holds its text.
#[test]
fn a_token_file_that_holds_no_token_is_refused_and_left_as_it_is() -> Result<(), Failed> {
    for (name, text) in [
        ("secret", "secret\n"),
        ("empty", ""),
        ("partial", "dev_0123"),
    ] {
        let directory = fresh(&format!("serve-spoilt-{name}"))?;
        std::fs::create_dir_all(&directory)?;
        kept::mode(&directory, 0o700)?;
        kept::file(&directory.join("token"), text, 0o600)?;
        let (status, line, err) = kept::started(&directory)?;
        assert_eq!(status, 1, "{name}");
        assert_eq!(
            line,
            json!({
                "ok": false,
                "command": "serve",
                "args": { "data": directory.to_str().ok_or("a path in UTF-8")? },
                "error": {
                    "code": "generic",
                    "reason": "data_unusable",
                    "answers": "operator",
                    "message": "The start cannot serve the data directory that `--data` names, as the directory stands.",
                    "details": { "cause": "The data directory's file `token` holds no development token." }
                },
                "fix": "Keep this directory, which may hold what was served: `munus describe data_unusable` lists the causes to mend. Or, where the store is a directory, run the command again with `--data` naming another, or a path where nothing is.",
                "next_actions": [{ "command": "munus serve --help", "description": "Show the form and the options that `serve` takes" }]
            }),
            "{name}"
        );
        assert_eq!(
            err,
            "note: `munus serve` did not start: the data directory's file `token` holds no development token: remove it, so that a new one is made there.\n",
            "{name}"
        );
        assert_eq!(
            std::fs::read_to_string(directory.join("token"))?,
            text,
            "{name}"
        );
    }
    Ok(())
}

/// Returns one event of each member of the sum, for the start of `munus serve --data kept`.
fn each_event() -> Result<Vec<Event>, Failed> {
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
    let args: Map<String, Value> = serde_json::from_value(json!({ "data": "kept" }))?;
    let serve = Serve::read(&args, |_| Ok(token.clone()))?;
    let failing = |kind, note: &str| Failing {
        space: "dev".to_owned(),
        kind,
        note: note.to_owned(),
        repeated: 0,
    };
    Ok(vec![
        Event::Ready(Ready::new(&serve, 50_123, Some(50_124))),
        Event::IssuerUnchecked("eks".to_owned()),
        Event::CourierFailed(failing(Failure::Unsure, "unavailable")),
        Event::FollowerFailed(failing(Failure::NotBuilt, "a read not built")),
        Event::CallFailed(failing(Failure::Fault, "a held value did not read back")),
        Event::CourierFailed(Failing {
            repeated: 12,
            ..failing(Failure::NotBuilt, "a step not built")
        }),
        Event::ActLanded(ActLanded {
            space: "dev".to_owned(),
            act: ActName::Send,
            id: Some(Content::new(json!("a1")).digest()?),
            revision: 4,
            made_as: Some("agent".to_owned()),
            task: Some("task-1".to_owned()),
            to: vec!["agent".to_owned(), "reviewer".to_owned()],
            opened: vec!["task-1".to_owned()],
        }),
        Event::ActRefused(ActRefused {
            space: "dev".to_owned(),
            act: ActName::Take,
            id: Content::new(json!("b1")).digest()?,
            reason: Reason::NotHolder,
        }),
        Event::TaskEnded(TaskEnded {
            space: "dev".to_owned(),
            task: "task-1".to_owned(),
            ending: Ending::Completed,
            detail: Some(Detail::Answer),
            revision: 7,
            seconds: 90,
        }),
        Event::Dropped(4),
        Event::Stopped(Why::Terminated),
    ])
}

/// A stream that keeps what is written to it, for the test to read back.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Kept {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Returns what a server's `Log` writes of `events`, told in order, in `form` without colour,
/// once the last is told: the stop, which a log writes once everything before it is written.
fn written(events: &[&Event], form: Form) -> Result<String, Failed> {
    let kept = Kept::default();
    let log = Log::new(form, (Box::new(kept.clone()), Colour::Off));
    for event in events {
        log.event(event)?;
    }
    let bytes = kept
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Ok(String::from_utf8(bytes)?)
}

/// Returns what a server's `Log` writes of `event` in `form`, without colour: told before the
/// stop, which a log writes last, and whose own lines are then taken off.
fn logged(event: &Event, form: Form) -> Result<String, Failed> {
    let stop = Event::Stopped(Why::Terminated);
    if event == &stop {
        return written(&[event], form);
    }
    let both = written(&[event, &stop], form)?;
    let after = written(&[&stop], form)?;
    let own = both
        .strip_suffix(&after)
        .ok_or("the stop's lines come last")?;
    Ok(own.to_owned())
}

/// The rendering of each event says what its line says: its name, then each field of the
/// line, in its order, and nothing else.
///
/// Scenario: one event of each member of the sum, `server.ready` for a start on the directory
/// `kept` at the port 50123, an issuer named with no `org`, a courier's failure, a follower's
/// failure, a call's failure, a courier's failure said again with the count of its repeats, a send
/// that landed on a task, to two addresses, a take refused, a task that ended, lines the log dropped and a stop; each written
/// by a server's `Log` as its line and in the readable form, without colour, told before the stop.
/// The log has standard output alone.
///
/// Expected behavior:
/// - each line is one line of JSON, an object whose `event` is the event's name;
/// - each rendering is, asserted whole, the line's `event` on a line of its own, then each
///   other field of the line as `  key: value`, or a list as `  key:` and each of it under that
///   as `    - value`, in the line's order; but the ready line's next actions, last, as an
///   output's readable form ends: `  next:`, then each command, and its description under it.
#[test]
fn the_rendering_of_each_event_says_what_its_line_says() -> Result<(), Failed> {
    for event in each_event()? {
        let line = logged(&event, Form::Json)?;
        let rendered = logged(&event, Form::Human)?;
        let Value::Object(fields) = serde_json::from_str::<Value>(line.trim_end())? else {
            return Err("an event's line is an object".into());
        };
        assert_eq!(line.matches('\n').count(), 1, "{line}");
        assert_eq!(fields["event"], event.name());
        let mut said = format!("{}\n", event.name());
        for (key, value) in fields.iter().filter(|(key, _)| *key != "event") {
            if key == "next_actions" {
                writeln!(said, "  next:")?;
                for one in value.as_array().ok_or("a list")? {
                    writeln!(said, "    {}", one["command"].as_str().ok_or("a text")?)?;
                    writeln!(
                        said,
                        "      {}",
                        one["description"].as_str().ok_or("a text")?
                    )?;
                }
                continue;
            }
            let Value::Array(each) = value else {
                writeln!(said, "  {key}: {}", value.as_str().ok_or("a text")?)?;
                continue;
            };
            writeln!(said, "  {key}:")?;
            for one in each {
                writeln!(said, "    - {}", one.as_str().ok_or("a text")?)?;
            }
        }
        assert_eq!(rendered, said);
    }
    Ok(())
}
