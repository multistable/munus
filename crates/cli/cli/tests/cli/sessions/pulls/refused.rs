// SPDX-License-Identifier: Apache-2.0
//! A pull of a session that does not hold its seat: refused `not_holder` in the registry's words,
//! where the read of its seat shows it `nothing`, which leaves the session's file as it was, and
//! where the server refuses the task it names; its one next action is the start that takes the seat.
//! Once the session starts again, the same line shows what waits. A pull that had to attend a turn
//! that had ended, and whose attend is refused `not_holder`, keeps its own help: a later start may
//! hold the seat. So does one whose take is refused `not_holder`, where the read showed the seat.
//! At a seat where nothing waits a pull is no refusal: it succeeds, and shows nothing.

use std::sync::atomic::{AtomicBool, Ordering};

use munus_cli::session::Sessions;
use munus_cli::{Call, Plane, Settings, SystemClock, Tree, Unanswered};
use serde_json::{Value, json};
use wire::{
    Act, Fact, FactKind, Read, Receipt, Refusal, Seen, Signal, Signalled, Text, Until, Waited,
};

use super::super::acts::scripted::{Scripted, Step};
use super::super::{Failed, KEPT, KEY, Place, START, answered, kept};
use super::{TURN, at, heard, once, pulled, seat, tree_of};

/// The answer of a read that shows its reader nothing.
fn nothing() -> Step {
    Step::Answer(200, json!({ "nothing": {} }).to_string())
}

/// Returns the output of `words` run by the program in `tree`, as JSON, and the number it exits
/// with.
fn exited(tree: &Tree, words: &[&str]) -> Result<(Value, u8), Failed> {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let answered = munus_cli::answer(tree, &words, &Settings::default(), &SystemClock)?;
    let output = answered.output();
    let line = serde_json::from_str(&output.line()?)?;
    Ok((line, output.exit_class().number()))
}

/// The commands `line` offers next.
fn next(line: &Value) -> Vec<&Value> {
    (line["next_actions"].as_array().into_iter().flatten())
        .map(|action| &action["command"])
        .collect()
}

/// Asserts that `line`, which exited with `exit`, is the refusal `not_holder` in the registry's own
/// words, and that its one next action is the start of a session.
fn assert_refused((line, exit): &(Value, u8)) {
    let said = |at: &str| line.pointer(at).cloned().unwrap_or_default();
    let reason = wire::Reason::NotHolder;
    assert_eq!(said("/ok"), json!(false), "{line}");
    assert_eq!(said("/error/reason"), json!("not_holder"), "{line}");
    assert_eq!(said("/error/message"), json!(reason.message()), "{line}");
    assert_eq!(said("/fix"), json!(reason.fix()), "{line}");
    assert_eq!(*exit, 4, "{line}");
    assert_eq!(
        said("/next_actions"),
        json!([{ "command": "munus register --help", "description": START }]),
        "{line}"
    );
}

/// A pull of new work whose own seat is `nothing` to the session is refused `not_holder`, whatever
/// the session's file names, and leaves that file as it was.
///
/// Scenario: a scripted server that answers the read of the seat `nothing`, as munus answers a
/// session that does not hold it (§2, §4.6), for each of three sessions: one with no turn open,
/// which took its registration anew; one whose turn is open and names `task-1`; and one whose
/// start's answer was lost, which knows no hold. `munus pull` in each.
///
/// Expected behavior:
/// - each is refused `not_holder`, in the registry's message and fix, and exits 4;
/// - each has one next action, `munus register --help`, whose words say that the session does not
///   hold its seat, and to start it again at its key and role;
/// - the server heard the read of the seat and no other call;
/// - the session's file is byte for byte what it was.
#[test]
fn a_pull_whose_seat_is_nothing_is_refused_and_changes_no_file() -> Result<(), Failed> {
    let place = Place::new("pulls-refused")?;
    let mut anew = place.session(KEY);
    anew.inherits = true;
    let mut open = place.session(KEY);
    (open.count, open.open) = (1, Some(TURN.to_owned()));
    (open.named, open.taken) = (vec!["task-1".to_owned()], vec!["task-1".to_owned()]);
    let mut lost = place.session(KEY);
    lost.hold = None;

    for mut session in [anew, open, lost] {
        let server = Scripted::start(vec![nothing()]);
        session.server = format!("http://{}", server.address());
        let tree = tree_of(&place, &session, once())?;
        let file = Sessions::of(&place.state()).file(KEY);
        let before = std::fs::read(&file)?;

        let refused = exited(&tree, &["pull"])?;

        assert_refused(&refused);
        assert_eq!(std::fs::read(&file)?, before, "{}", refused.0);
        let calls = heard(&server, 1)?;
        assert_eq!(
            (calls[0].0.as_str(), &calls[0].1["of"]),
            ("reads", &json!({ "seat": "agent/ana" }))
        );
        assert_eq!(server.rest().len(), 0, "{}", refused.0);
    }
    Ok(())
}

/// A plane at whose seat `task-1` waits, and where the session's registration has ended: until a
/// take of the seat lands, a read of it answers `nothing`, and every other call is refused
/// `not_holder`; from then on a read shows the task until it is taken, and a pull what it names.
#[derive(Default)]
struct Ended {
    /// Whether the seat was taken again.
    held: AtomicBool,
    /// Whether `task-1` was taken.
    taken: AtomicBool,
}

impl Ended {
    /// The refusal of a call made as a seat its author does not hold; nothing where it holds it.
    fn holding(&self) -> Result<(), Unanswered> {
        if self.held.load(Ordering::SeqCst) {
            return Ok(());
        }
        Err(Unanswered::Refused {
            refusal: Box::new(Refusal::not_holder()),
            kept: false,
        })
    }
}

/// A fault of the plane, in the words of `error`.
fn fault(error: &dyn std::fmt::Display) -> Unanswered {
    Unanswered::Fault(error.to_string())
}

impl Plane for Ended {
    fn act(&self, _: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        let mut receipt = Receipt::new(act).map_err(|error| fault(&error))?;
        if act.declared.iter().any(Value::is_string) {
            self.held.store(true, Ordering::SeqCst);
            let hold = Text::new("hold-1").map_err(|error| fault(&error))?;
            receipt.opened.push(Fact::new(FactKind::Hold, hold));
            return Ok(receipt);
        }
        self.holding()?;
        self.taken.store(true, Ordering::SeqCst);
        Ok(receipt)
    }

    fn again(&self, _: &Call<'_>, _: &client::Retry) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn signal(&self, _: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        let Signal::Pull(pull) = signal else {
            return Err(Unanswered::Unreached);
        };
        self.holding()?;
        let shown: Vec<Value> = (pull.tasks.iter())
            .map(|task| json!({ "task": task, "message": { "author": "agent/bo" } }))
            .collect();
        let kept = json!({ "pull": { "turn": pull.turn, "shown": shown } });
        serde_json::from_value(kept).map_err(|error| fault(&error))
    }

    fn read(&self, _: &Call<'_>, _: &Read) -> Result<Seen, Unanswered> {
        let waiting = if self.taken.load(Ordering::SeqCst) {
            vec![]
        } else {
            vec!["task-1"]
        };
        let seen = if self.holding().is_ok() {
            json!({ "seat": { "unattended": waiting.len().to_string(), "gated": "0", "waiting": waiting } })
        } else {
            json!({ "nothing": {} })
        };
        serde_json::from_value(seen).map_err(|error| fault(&error))
    }

    fn wait(&self, _: &Call<'_>, _: &Read, _: (u16, Until)) -> Result<Waited, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn ready(&self, _: &Call<'_>) -> Result<(), Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn health(&self, _: &Call<'_>) -> Result<wire::Health, Unanswered> {
        Err(Unanswered::Unreached)
    }
}

/// A session refused its pull is shown, once it starts again at its key and role, the task that
/// waited at its seat all along.
///
/// Scenario: a plane at whose seat `task-1` waits, and where `ana`'s registration has ended, so
/// that a read of the seat answers her `nothing` until a take of it lands (§2, §4.6): `munus pull`;
/// `munus register --role agent --data data`; `munus pull`.
///
/// Expected behavior:
/// - the first pull is refused `not_holder`, in the registry's message and fix, exits 4, and its
///   one next action is `munus register --help`;
/// - the start is answered, at the same key and seat;
/// - the second pull shows `task-1`, and exits 0;
/// - its one next action is `munus read news`, and the session's file names the task.
#[test]
fn a_session_that_starts_again_is_shown_what_its_refused_pull_was_not() -> Result<(), Failed> {
    let place = Place::new("pulls-refused-again")?;
    let tree = tree_of(&place, &place.session(KEY), Ended::default())?;

    let refused = exited(&tree, &["pull"])?;
    let started = answered(&tree, &["register", "--role", "agent", "--data", "data"])?;
    let (line, exit) = exited(&tree, &["pull"])?;

    assert_refused(&refused);
    let begun = &started["result"]["register"];
    assert_eq!(
        (&begun["key"], &begun["seat"]),
        (&json!(KEY), &json!("agent/ana")),
        "{started}"
    );
    let shown = &line["result"]["pull"]["shown"];
    assert_eq!(shown.as_array().map(Vec::len), Some(1), "{line}");
    assert_eq!(shown[0]["task"], "task-1", "{line}");
    assert_eq!(exit, 0, "{line}");
    assert_eq!(next(&line), ["munus read news"], "{line}");
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(kept.named, ["task-1"]);
    Ok(())
}

/// A pull of a task by its id that the server refuses `not_holder` leads to the start too, since the
/// server refuses a pull so only where its author does not attend the seat it is made as (§4.6).
///
/// Scenario: a scripted server that answers `munus pull task-1` with the refusal `not_holder`, as
/// munus answers a session that does not hold its seat.
///
/// Expected behavior:
/// - the pull is refused `not_holder`, in the registry's message and fix, and exits 4;
/// - its one next action is `munus register --help`, and none is its own help;
/// - the server heard the pull and no read before it.
#[test]
fn a_pull_of_a_task_refused_not_holder_leads_to_a_start() -> Result<(), Failed> {
    let place = Place::new("pulls-refused-named")?;
    let problem = wire::Problem::new(Refusal::not_holder(), 409, None)?;
    let server = Scripted::start(vec![Step::Answer(409, serde_json::to_string(&problem)?)]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let refused = exited(&tree, &["pull", "task-1"])?;

    assert_refused(&refused);
    let calls = heard(&server, 1)?;
    assert_eq!(calls[0].0, "signals");
    assert_eq!(server.rest().len(), 0, "{}", refused.0);
    Ok(())
}

/// A pull whose turn had ended, and whose attend of that turn is refused `not_holder`, keeps its own
/// help. The attend names the session's own registration, so it is refused so where that has ended,
/// though a later start of the same principal may hold the seat: the pull before it, refused
/// `turn_ended`, was not refused `not_holder`. A start here would take the seat from that later one,
/// whose acts would then be refused `superseded` (§3.3).
///
/// Scenario: a session whose turn is open and names `task-1`, and a scripted server that refuses each
/// pull into that turn `turn_ended`, the pull itself and the one the attend owes, and the attend
/// `not_holder`: `munus pull task-1`; and `munus pull`, whose read of the seat shows it, nothing
/// waiting.
///
/// Expected behavior:
/// - each is refused `not_holder`, and exits 4;
/// - each has one next action, `munus pull --help`, and none is `munus register --help`;
/// - the server heard the two pulls and the attend, after the read where the pull names no task, and
///   no other call.
#[test]
fn a_pull_whose_ended_turn_cannot_be_attended_leads_to_no_start() -> Result<(), Failed> {
    let refusing = |refusal: Refusal| -> Result<Step, Failed> {
        let problem = wire::Problem::new(refusal, 409, None)?;
        Ok(Step::Answer(409, serde_json::to_string(&problem)?))
    };
    let settling = || -> Result<Vec<Step>, Failed> {
        Ok(vec![
            refusing(Refusal::turn_ended())?,
            refusing(Refusal::turn_ended())?,
            refusing(Refusal::not_holder())?,
        ])
    };
    let after_a_read = [vec![seat(&[])], settling()?].concat();
    let table = [
        (
            &["pull", "task-1"][..],
            settling()?,
            &["signals", "signals", "acts"][..],
        ),
        (
            &["pull"],
            after_a_read,
            &["reads", "signals", "signals", "acts"],
        ),
    ];
    for (words, steps, calls) in table {
        let place = Place::new("pulls-refused-ended")?;
        let server = Scripted::start(steps);
        let mut session = at(&place, server.address());
        (session.count, session.open) = (1, Some(TURN.to_owned()));
        (session.named, session.taken) = (vec!["task-1".to_owned()], vec!["task-1".to_owned()]);
        let tree = tree_of(&place, &session, once())?;

        let (line, exit) = exited(&tree, words)?;

        assert_eq!(line["error"]["reason"], "not_holder", "{line}");
        assert_eq!(exit, 4, "{line}");
        assert_eq!(next(&line), ["munus pull --help"], "{line}");
        let routes: Vec<String> = (heard(&server, calls.len())?.into_iter())
            .map(|(route, _)| route)
            .collect();
        assert_eq!(routes, calls, "{line}");
        assert_eq!(server.rest().len(), 0, "{line}");
    }
    Ok(())
}

/// A pull whose take, made now, is refused `not_holder` is refused so too: the read showed the seat,
/// so the session's principal attends it, and the take names the session's own registration, which
/// has ended though a later start of the same principal holds the seat. It is no race lost for the
/// task, and it leads to no start, which would take the seat from that later one (§3.3).
///
/// Scenario: a session whose turn is open and names `task-0`, which it took, and which keeps a send
/// whose answer was lost; a scripted server that answers the read of its seat with `task-1` and
/// `task-2` waiting, refuses each take `not_holder`, and would answer a pull with `task-0` shown;
/// `munus pull`.
///
/// Expected behavior:
/// - it is refused `not_holder`, in the registry's message and fix, and exits 4;
/// - its one next action is `munus pull --help`, and none is `munus register --help`;
/// - the server heard the read, the take of `task-1` under the session's hold, and no other call;
/// - the session's file is byte for byte what it was: no other act unsure, no task named or taken
///   more, and the same turn open.
#[test]
fn a_pull_whose_take_is_refused_not_holder_is_refused_and_leads_to_no_start() -> Result<(), Failed>
{
    let place = Place::new("pulls-refused-replaced")?;
    let problem = wire::Problem::new(Refusal::not_holder(), 409, None)?;
    let refusing = Step::Answer(409, serde_json::to_string(&problem)?);
    let server = Scripted::start(vec![
        seat(&["task-1", "task-2"]),
        refusing.clone(),
        refusing,
        Step::Answer(200, pulled(&["task-0"]).to_string()),
    ]);
    let mut session = at(&place, server.address());
    (session.count, session.open) = (1, Some(TURN.to_owned()));
    (session.named, session.taken) = (vec!["task-0".to_owned()], vec!["task-0".to_owned()]);
    session.unsure = vec![kept(KEPT[0].0, KEPT[0].1)?];
    let tree = tree_of(&place, &session, once())?;
    let file = Sessions::of(&place.state()).file(KEY);
    let before = std::fs::read(&file)?;

    let (line, exit) = exited(&tree, &["pull"])?;

    let reason = wire::Reason::NotHolder;
    assert_eq!(line["error"]["reason"], "not_holder", "{line}");
    assert_eq!(line["error"]["message"], reason.message(), "{line}");
    assert_eq!(line["fix"], reason.fix(), "{line}");
    assert_eq!(exit, 4, "{line}");
    assert_eq!(next(&line), ["munus pull --help"], "{line}");
    let calls = heard(&server, 2)?;
    assert_eq!(
        (calls[0].0.as_str(), calls[1].0.as_str()),
        ("reads", "acts")
    );
    assert_eq!(
        calls[1].1["declared"],
        json!([["task", "task-1"]]),
        "{calls:?}"
    );
    assert_eq!(
        calls[1].1["under"]["hold"],
        json!(session.hold),
        "{calls:?}"
    );
    assert_eq!(server.rest().len(), 0, "{line}");
    assert_eq!(std::fs::read(&file)?, before, "{line}");
    Ok(())
}

/// Every other command that is refused `not_holder` keeps its own help: that refusal has causes there
/// that no start mends, as where a later start holds the seat.
///
/// Scenario: a scripted server that refuses each call `not_holder`; `munus send agent/bo --text
/// ready`, `munus take task-1`, `munus answer task-1 --text ready`, `munus release task-1` and
/// `munus wait seat --seconds 0`.
///
/// Expected behavior:
/// - each is refused `not_holder`, and exits 4;
/// - each has one next action, the help of its own command.
#[test]
fn another_command_refused_not_holder_keeps_its_own_help() -> Result<(), Failed> {
    let place = Place::new("pulls-refused-others")?;
    let problem = wire::Problem::new(Refusal::not_holder(), 409, None)?;
    let refusing = Step::Answer(409, serde_json::to_string(&problem)?);
    let server = Scripted::start(vec![refusing]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    for words in [
        &["send", "agent/bo", "--text", "ready"][..],
        &["take", "task-1"],
        &["answer", "task-1", "--text", "ready"],
        &["release", "task-1"],
        &["wait", "seat", "--seconds", "0"],
    ] {
        let (line, exit) = exited(&tree, words)?;

        assert_eq!(line["error"]["reason"], "not_holder", "{line}");
        assert_eq!(exit, 4, "{line}");
        let help = format!("munus {} --help", words[0]);
        assert_eq!(next(&line), [&json!(help)], "{line}");
    }
    Ok(())
}

/// A pull at a seat where nothing waits is no refusal: it succeeds, shows nothing, and leads to the
/// seat's news.
///
/// Scenario: a scripted server that answers the read of the seat with nothing waiting, as munus
/// answers a session that holds its seat; `munus pull`.
///
/// Expected behavior:
/// - the pull answers the name of the turn that the next pull opens and nothing shown, and exits 0;
/// - its one next action is `munus read news`.
#[test]
fn a_pull_where_nothing_waits_succeeds_and_shows_nothing() -> Result<(), Failed> {
    let place = Place::new("pulls-refused-empty")?;
    let server = Scripted::start(vec![seat(&[])]);
    let tree = tree_of(&place, &at(&place, server.address()), once())?;

    let (line, exit) = exited(&tree, &["pull"])?;

    assert_eq!(
        line["result"],
        json!({ "pull": { "turn": TURN, "shown": [] } }),
        "{line}"
    );
    assert_eq!(exit, 0, "{line}");
    assert_eq!(next(&line), ["munus read news"], "{line}");
    Ok(())
}
