// SPDX-License-Identifier: Apache-2.0
//! A plan through the line alone (§5): `send --plan`, its expiry reckoned from the world's clock;
//! the read of its gated act, which offers the apply of the digest of the form it shows while the
//! plan waits, and nothing once it passed, expired or ended; and `apply`, whose failed pass is
//! answered as `plan_ended` with the failed check's values, the same at `again`, and whose pass
//! offers what a send to a list offers. Each next action is run as it is printed.

use std::sync::Arc;

use munus_cli::session::{STATE_DIR, Sessions};
use munus_cli::{SystemRandom, Tree, World};
use serde_json::{Value, json};

use super::{given, refused};
use crate::census::words_of;
use crate::sessions::plane::{
    BURST_ONCE, BURST_PLAN, ENDED_ONCE, ENDED_PLAN, FORM_DIGEST, GATED, SPENT_PLANS, Shared,
};
use crate::sessions::{Failed, KEY, Place, answered};

/// The instant a world's clock holds in these tests.
const NOW: u64 = 1000;

/// The readable form of an apply whose pass the plane fails `undeclared`, as the renderer writes it,
/// line by line.
const APPLIED_READABLY: [&str; 17] = [
    "ok: false",
    "command: apply",
    "args:",
    "  plan: sha256:3333333333333333333333333333333333333333333333333333333333333333",
    "error:",
    "  code: refused",
    "  reason: plan_ended",
    "  answers: caller",
    "  message: The apply names a plan that no longer waits.",
    "  details:",
    "    state: undeclared",
    "    nearest:",
    "      - agent",
    "fix: Give the apply up. Where `state` is `passed`, the plan's send was made already; else make the plan again, once what `state` names is fixed, and apply the digest that its admission answers.",
    "next:",
    "  munus read gated gated-act-1",
    "    Read how the plan ended and what it held, to make it again once that is fixed",
];

/// Returns the program in `place`, whose session is `ana`'s with no turn open, in a world whose
/// clock holds [`NOW`].
fn held(place: &Place) -> Result<Tree, Failed> {
    Sessions::at(&place.state())?.write(&place.session(KEY), &SystemRandom)?;
    let state = place.state();
    Ok(munus_cli::tree_in(World::timed(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        Shared(Arc::clone(&place.plane)),
        || NOW,
    ))?)
}

/// Returns the next actions `line` offers, each as its command and its description.
fn offered(line: &Value) -> Vec<(String, String)> {
    (line["next_actions"].as_array().into_iter().flatten())
        .map(|next| {
            let text = |key: &str| next[key].as_str().unwrap_or_default().to_owned();
            (text("command"), text("description"))
        })
        .collect()
}

/// Runs the one next action `line` offers, as a shell splits it, and returns what it printed.
fn followed(tree: &Tree, line: &Value) -> Result<Value, Failed> {
    let [(command, _)] = offered(line).try_into().map_err(|_| "one next action")?;
    let words = words_of(&command).ok_or("a line of the program")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    answered(tree, &words)
}

/// Runs `words` with `--human`, and returns the readable form it printed, with no colour: on its
/// standard output, then on its standard error, where a refusal goes.
fn readable(tree: &Tree, words: &[&str]) -> Result<String, Failed> {
    let words: Vec<String> = (words.iter().chain(&["--human"]))
        .map(|word| (*word).to_owned())
        .collect();
    let settings = munus_cli::Settings::default();
    let answered = munus_cli::answer(tree, &words, &settings, &munus_cli::SystemClock)?;
    let (mut out, mut err, off) = (Vec::new(), Vec::new(), munus_cli::Colour::Off);
    munus_cli::print(
        &answered,
        &mut munus_cli::Streams::new((&mut out, off), (&mut err, off)),
    )?;
    out.extend(err);
    Ok(String::from_utf8(out)?)
}

/// A plan states when it expires, an hour on by the world's clock unless `--expires-in` says how
/// long, among its pairs in the order of their names.
///
/// Scenario: in a world whose clock holds 1000, ana runs `munus send agent/bo agent/cy --text
/// status --plan`; then with `--expires-in 600`; then with `--deadline 9000 --turn none` (§5).
/// What varies is the options.
///
/// Expected behavior:
/// - the plane is given three sends to the list, each stating `plan`, `true`;
/// - the first expires at 4600, an hour on; the second at 1600; the third at 4600, after its
///   deadline and before its turn.
#[test]
fn a_plan_expires_an_hour_on_by_the_world_s_clock_unless_it_says_how_long() -> Result<(), Failed> {
    let place = Place::new("planned-expires")?;
    let tree = held(&place)?;
    let plan = ["send", "agent/bo", "agent/cy", "--text", "status", "--plan"];
    let lines: [&[&str]; 3] = [
        &[],
        &["--expires-in", "600"],
        &["--deadline", "9000", "--turn", "none"],
    ];

    for more in lines {
        answered(&tree, &[&plan[..], more].concat())?;
    }

    let to = json!(["agent/bo", "agent/cy"]);
    let under = json!({ "hold": "hold-0", "incarnation": "1" });
    let sent = |declared: Value| json!({ "act": "send", "as": { "seat": "agent/ana" }, "declared": declared, "content": "status", "under": under });
    assert_eq!(
        given(&place)?,
        [
            sent(json!([to, ["expires", "4600"], ["plan", true]])),
            sent(json!([to, ["expires", "1600"], ["plan", true]])),
            sent(json!([
                to,
                ["deadline", "9000"],
                ["expires", "4600"],
                ["plan", true],
                ["turn", "none"]
            ])),
        ]
    );
    Ok(())
}

/// An expiry on a send that is no plan, and an apply of no plan's digest, are refused before any
/// call, the first naming the option in its usage.
///
/// Scenario: ana runs `munus send agent/bo --text status --expires-in 600`, with no `--plan`; then
/// `munus apply sha256:cf82`, a digest cut short.
///
/// Expected behavior:
/// - the send is refused `invalid_usage`, its usage the send's template, which shows
///   `--expires-in` beside `--plan` alone;
/// - the apply is refused `invalid_value` of `<plan>`, naming what a plan's digest is;
/// - the plane is given no act.
#[test]
fn an_expiry_without_a_plan_and_no_plan_s_digest_are_refused_before_any_call() -> Result<(), Failed>
{
    let place = Place::new("planned-usage")?;
    let tree = held(&place)?;

    let expiry = answered(
        &tree,
        &[
            "send",
            "agent/bo",
            "--text",
            "status",
            "--expires-in",
            "600",
        ],
    )?;
    let digest = answered(&tree, &["apply", "sha256:cf82"])?;

    let (reason, details) = refused(&expiry);
    assert_eq!(reason, "invalid_usage");
    let usage = details["usage"].as_str().unwrap_or_default();
    assert!(
        usage.contains(" [--plan [--expires-in <expires_in>]] "),
        "{usage}"
    );
    let expected = "a plan's digest: `sha256:` and 64 lower-case hexadecimal digits";
    assert_eq!(
        refused(&digest),
        (
            json!("invalid_value"),
            json!({ "option": "<plan>", "value": "sha256:cf82", "expected": expected })
        )
    );
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// A plan's answer offers the read of its gated act alone, and that read, while the plan waits,
/// offers the apply of the digest of the form it shows, not of the digest it states.
///
/// Scenario: ana runs `munus send agent/bo agent/cy --text status --plan`, whose plane answers the
/// gated act it waits as; then the one next action it offers, as printed. That read shows the form
/// of the known answers' third plan beside a digest that is another (§5).
///
/// Expected behavior:
/// - the plan's answer says, beside its plan, that it wakes no one, `"wakes":"none"`;
/// - the plan offers one next action, the read of the gated act its receipt names, "Read what the
///   plan holds before you apply it";
/// - the read offers one next action, `munus apply` of the known answer's digest of that form;
/// - the digest the read states beside the form is another, and is not offered.
#[test]
fn a_plan_offers_its_read_and_its_read_the_apply_of_the_form_it_shows() -> Result<(), Failed> {
    let place = Place::new("planned-read")?;
    let tree = held(&place)?;

    let planned = answered(
        &tree,
        &["send", "agent/bo", "agent/cy", "--text", "status", "--plan"],
    )?;
    let read = followed(&tree, &planned)?;

    let [(command, why)] = offered(&planned)
        .try_into()
        .map_err(|_| "one next action")?;
    let gated = planned["result"]["opened"][0]["fact"].as_str();
    assert_eq!(gated, Some(GATED), "{planned}");
    assert_eq!(planned["result"]["wakes"], "none", "{planned}");
    assert_eq!(
        words_of(&command),
        Some(vec![
            "read".to_owned(),
            "gated".to_owned(),
            GATED.to_owned()
        ])
    );
    assert_eq!(why, "Read what the plan holds before you apply it");
    let [(apply, _)] = offered(&read).try_into().map_err(|_| "one next action")?;
    assert_eq!(apply, format!("munus apply {FORM_DIGEST}"));
    let stated = read["result"]["gated"]["plan"]["digest"].as_str();
    assert_ne!(stated, Some(FORM_DIGEST), "{read}");
    Ok(())
}

/// The read of a plan that passed, expired or ended offers no apply, and an ended plan's read
/// shows how it ended.
///
/// Scenario: ana runs `munus read gated passed`, `munus read gated expired` and `munus read gated
/// ended`, three gated acts the plane shows in those states, each with its form (§5). What varies
/// is the state.
///
/// Expected behavior:
/// - each read offers nothing;
/// - the ended plan's read shows `ending`, `undeclared`.
#[test]
fn the_read_of_a_plan_that_waits_no_longer_offers_no_apply() -> Result<(), Failed> {
    let place = Place::new("planned-over")?;
    let tree = held(&place)?;

    let mut reads = Vec::new();
    for state in ["passed", "expired", "ended"] {
        reads.push(answered(&tree, &["read", "gated", state])?);
    }

    for read in &reads {
        assert_eq!(offered(read), Vec::new(), "{read}");
    }
    assert_eq!(reads[2]["result"]["gated"]["ending"], "undeclared");
    Ok(())
}

/// An apply whose plan's pass failed is answered as refused `plan_ended`, with the code of the
/// check that failed and its values, and offers the read of the plan's gated act.
///
/// Scenario: ana runs `munus apply` of a plan whose pass the plane fails `undeclared`, naming the
/// nearest declared role, `agent`: it answers the apply's receipt, which opens nothing and says how
/// the plan ended (§5); then the one next action it offers, as printed.
///
/// Expected behavior:
/// - the line is refused `plan_ended`, of the class `refused`, its details `state` `undeclared`
///   and `nearest` `["agent"]`;
/// - it offers one next action, the read of the gated act the receipt names, "Read how the plan
///   ended and what it held, to make it again once that is fixed";
/// - that read runs as it is printed.
#[test]
fn an_apply_whose_pass_failed_is_refused_with_its_values_and_offers_its_plan_s_read()
-> Result<(), Failed> {
    let place = Place::new("planned-ended")?;
    let tree = held(&place)?;

    let applied = answered(&tree, &["apply", ENDED_PLAN])?;
    let read = followed(&tree, &applied)?;

    let details = json!({ "state": "undeclared", "nearest": ["agent"] });
    assert_eq!(
        refused(&applied),
        (json!("plan_ended"), details),
        "{applied}"
    );
    assert_eq!(applied["error"]["code"], "refused");
    let [(command, why)] = offered(&applied)
        .try_into()
        .map_err(|_| "one next action")?;
    assert_eq!(
        words_of(&command),
        Some(vec![
            "read".to_owned(),
            "gated".to_owned(),
            GATED.to_owned()
        ])
    );
    assert_eq!(
        why,
        "Read how the plan ended and what it held, to make it again once that is fixed"
    );
    assert_eq!(read["ok"], true, "{read}");
    Ok(())
}

/// An apply whose plan's pass a burst line failed offers to make the plan again, not to read it:
/// nothing in the plan is to be fixed, and the making says when the line admits it.
///
/// Scenario: ana runs `munus apply` of a plan whose pass the plane fails `burst`, at the line
/// `2/1m`, with no time, as a pass says it (§5; §6.7); then the one next action it offers, as
/// printed.
///
/// Expected behavior:
/// - the line is refused `plan_ended`, its details `state` `burst` and `line` `2/1m`;
/// - it offers one next action, `munus send --help`, "Make the plan again with `--plan`: a plan that
///   ended is never applied again, and its making is told what stops it now, if anything does";
/// - that next action runs as it is printed.
#[test]
fn an_apply_whose_pass_a_burst_line_failed_offers_to_make_the_plan_again() -> Result<(), Failed> {
    let place = Place::new("planned-burst")?;
    let tree = held(&place)?;

    let applied = answered(&tree, &["apply", BURST_PLAN])?;
    let help = followed(&tree, &applied)?;

    let details = json!({ "state": "burst", "line": "2/1m" });
    assert_eq!(
        refused(&applied),
        (json!("plan_ended"), details),
        "{applied}"
    );
    let [(command, why)] = offered(&applied)
        .try_into()
        .map_err(|_| "one next action")?;
    assert_eq!(
        words_of(&command),
        Some(vec!["send".to_owned(), "--help".to_owned()])
    );
    assert_eq!(why, MADE_AGAIN);
    assert_eq!(help["ok"], true, "{help}");
    Ok(())
}

/// Why the making of a plan again is offered after a plan that did not pass.
const MADE_AGAIN: &str = "Make the plan again with `--plan`: a plan that ended is never applied again, and its making is told what stops it now, if anything does";

/// The server's own `plan_ended`, at an apply of a plan that no longer waits, offers what the
/// receipt of a failed pass offers of the same state, with no read to offer: the making again for
/// a plan that did not pass, and the apply's help for one that passed.
///
/// Scenario: ana runs `munus apply` of three plans the plane refuses `plan_ended`: one that
/// expired, one whose pass a lookup failed, `undeclared`, and one that passed (§5); then each next
/// action, as printed.
///
/// Expected behavior:
/// - each is refused `plan_ended`, its details `state` the plan's state alone;
/// - the expired plan and the one ended `undeclared` each offer one next action, `munus send
///   --help`, "Make the plan again with `--plan`: a plan that ended is never applied again, and its
///   making is told what stops it now, if anything does";
/// - the plan that passed offers one next action, `munus apply --help`;
/// - each next action runs as it is printed.
#[test]
fn the_server_s_plan_ended_offers_the_making_again_save_for_a_plan_that_passed()
-> Result<(), Failed> {
    let place = Place::new("planned-spent")?;
    let tree = held(&place)?;

    for (state, digest) in SPENT_PLANS {
        let applied = answered(&tree, &["apply", digest])?;
        let next = followed(&tree, &applied)?;

        let details = json!({ "state": state });
        assert_eq!(
            refused(&applied),
            (json!("plan_ended"), details),
            "{applied}"
        );
        let [(command, why)] = offered(&applied)
            .try_into()
            .map_err(|_| "one next action")?;
        let leaf = if state == "passed" { "apply" } else { "send" };
        assert_eq!(
            words_of(&command),
            Some(vec![leaf.to_owned(), "--help".to_owned()]),
            "{state}"
        );
        if state != "passed" {
            assert_eq!(why, MADE_AGAIN, "{state}");
        }
        assert_eq!(next["ok"], true, "{next}");
    }
    Ok(())
}

/// The readable form of a plan's answer says, as a line of its own, that the plan wakes no one; that
/// of an apply whose pass failed says the refusal, its values and the read it offers.
///
/// Scenario: ana runs `munus send agent/bo agent/cy --text status --plan --human`; then `munus apply`
/// of a plan whose pass the plane fails `undeclared`, with `--human` (§5).
///
/// Expected behavior:
/// - the plan's readable form holds, within its result, the line `wakes: none`;
/// - the apply's readable form is the snapshot below, line for line.
#[test]
fn the_readable_forms_of_a_plan_and_of_a_failed_pass_say_what_the_lines_say() -> Result<(), Failed>
{
    let place = Place::new("planned-readable")?;
    let tree = held(&place)?;

    let planned = readable(
        &tree,
        &["send", "agent/bo", "agent/cy", "--text", "status", "--plan"],
    )?;
    let applied = readable(&tree, &["apply", ENDED_PLAN])?;

    assert!(planned.contains("\n  wakes: none\n"), "{planned}");
    assert_eq!(
        applied.lines().collect::<Vec<_>>(),
        APPLIED_READABLY,
        "{applied}"
    );
    Ok(())
}

/// An apply whose answer was lost, sent again by `again`, is answered as its first answer would
/// have been: the same refusal, with the same next action, whether a lookup or a burst line failed
/// its pass.
///
/// Scenario: ana runs `munus apply` of a plan whose pass the plane fails `undeclared`, and whose
/// first answer it loses; then the one next action that offers, `munus again <id>`, as printed;
/// then `munus apply` of another such plan, answered at once. Then the same for plans whose pass a
/// burst line fails (§5; §8.1, step 2).
///
/// Expected behavior:
/// - each apply is answered `unsure`;
/// - each `again` is refused `plan_ended`, with the details and the next action of the apply
///   answered at once: the read of the plan after `undeclared`, the making again after `burst`.
#[test]
fn an_apply_sent_again_is_answered_as_its_first_answer_would_have_been() -> Result<(), Failed> {
    let place = Place::new("planned-again")?;
    let tree = held(&place)?;

    for (once, plan, leaf) in [
        (ENDED_ONCE, ENDED_PLAN, "read"),
        (BURST_ONCE, BURST_PLAN, "send"),
    ] {
        let lost = answered(&tree, &["apply", once])?;
        let again = followed(&tree, &lost)?;
        let first = answered(&tree, &["apply", plan])?;

        assert_eq!(refused(&lost).0, "unsure", "{lost}");
        assert_eq!(again["error"], first["error"], "{again}");
        assert_eq!(offered(&again), offered(&first));
        let [(command, _)] = offered(&again).try_into().map_err(|_| "one next action")?;
        assert_eq!(
            words_of(&command)
                .and_then(|words| words.first().cloned())
                .as_deref(),
            Some(leaf)
        );
    }
    Ok(())
}

/// An apply is made under the hold the session's start began at its seat, as every act made as
/// the seat is, so that a newer start fences it.
///
/// Scenario: ana runs `munus apply` of a plan whose pass the plane answers with the root of its
/// copies (§3.3, rule 3; §5).
///
/// Expected behavior:
/// - the plane is given one apply, as ana's seat, of the plan's digest, under the hold `hold-0` at
///   the incarnation `1`.
#[test]
fn an_apply_is_made_under_the_hold_of_the_session_s_seat() -> Result<(), Failed> {
    let place = Place::new("planned-under")?;
    let tree = held(&place)?;

    answered(&tree, &["apply", FORM_DIGEST])?;

    let under = json!({ "hold": "hold-0", "incarnation": "1" });
    let applied = json!({ "act": "apply", "as": { "seat": "agent/ana" }, "declared": [["plan", FORM_DIGEST]], "under": under });
    assert_eq!(given(&place)?, [applied]);
    Ok(())
}

/// An apply whose pass holds offers what a send to a list offers for the same receipt: the read now
/// of the message whose copies it opened.
///
/// Scenario: ana runs `munus apply` of a plan whose pass the plane answers with the root of its
/// copies, `message-1`; then `munus send agent/bo agent/cy --text status`, which it answers alike
/// (§4.7, §5).
///
/// Expected behavior:
/// - the apply prints its receipt, naming `message-1`;
/// - it offers the very next actions the send to the list offers, `munus wait message-1 --seconds
///   0`.
#[test]
fn an_apply_that_passed_offers_what_a_send_to_a_list_offers() -> Result<(), Failed> {
    let place = Place::new("planned-passed")?;
    let tree = held(&place)?;

    let applied = answered(&tree, &["apply", FORM_DIGEST])?;
    let sent = answered(&tree, &["send", "agent/bo", "agent/cy", "--text", "status"])?;

    assert_eq!(
        applied["result"]["opened"][0]["fact"], "message-1",
        "{applied}"
    );
    assert_eq!(offered(&applied), offered(&sent));
    let [(command, _)] = offered(&sent).try_into().map_err(|_| "one next action")?;
    assert_eq!(command, "munus wait message-1 --seconds 0");
    Ok(())
}
