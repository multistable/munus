// SPDX-License-Identifier: Apache-2.0
//! A problem, a refusal as an HTTP answer carries it: its examples, its address, the refusal it carries and its status.

mod answers;

use std::path::Path;

use munus_wire::{Code, Error, Open, Problem, Reason, ReasonEntry, Refusal, Text};
use serde_json::json;

use crate::fixtures::{Written, newer_written_back, refused, written_back};

const PROBLEM_VALID: &str = include_str!("../../fixtures/problem/valid.ndjson");
const PROBLEM_NEWER: &str = include_str!("../../fixtures/problem/newer.json");
const PROBLEM_INVALID: &str = include_str!("../../fixtures/problem/invalid.json");

impl Written for Problem {
    fn written(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }
}

/// Every valid problem is written back byte for byte, and each of its forms is there.
///
/// Scenario: the problems that every language reads as valid, one a line: the
/// plane's refusal of a message by the limit for a pair, which names its rule;
/// of an act under an id another act holds, with a key its reason does not
/// declare, once with what that act opened and once with `null`, where it
/// opened nothing; of a pull into a turn that has ended; a refusal of a command's
/// option, under a code other than `refused`, with the keys its reason
/// declares; and one of a reason this version does not know, at an address a
/// later version gives.
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the reasons are, in order, `pair`, `id_conflict` twice, `turn_ended`,
///   `invalid_value` and the text `a_later_reason`;
/// - the statuses are, in order, 409 four times, 400 and 409;
/// - the rules are, in order, `limit for a pair`, none four times and
///   `a later guard`;
/// - the last keeps the address it was given.
#[test]
fn every_valid_problem_is_written_back_byte_for_byte_and_each_form_is_there() {
    let problems: Vec<Problem> = written_back(PROBLEM_VALID).unwrap();
    let reasons: Vec<String> = problems
        .iter()
        .map(|problem| match problem.refusal().reason() {
            Open::Known(reason) => reason.name().to_owned(),
            Open::Unknown(text) => text.as_str().to_owned(),
        })
        .collect();
    assert_eq!(
        reasons,
        [
            "pair",
            "id_conflict",
            "id_conflict",
            "turn_ended",
            "invalid_value",
            "a_later_reason"
        ]
    );
    let statuses: Vec<u16> = problems.iter().map(Problem::status).collect();
    assert_eq!(statuses, [409, 409, 409, 409, 400, 409]);
    let rules: Vec<Option<&str>> = problems
        .iter()
        .map(|problem| problem.rule().map(Text::as_str))
        .collect();
    assert_eq!(
        rules,
        [
            Some("limit for a pair"),
            None,
            None,
            None,
            None,
            Some("a later guard")
        ]
    );
    assert_eq!(
        problems.last().map(|problem| problem.page().as_str()),
        Some("https://example.org/a-later-address/a_later_reason")
    );
}

/// Every problem that a later version wrote is written back without what it added.
///
/// Scenario: six problems that carry what a later version may write, RFC
/// 9457's `detail` and `instance` on one, `next_actions` on another, and on two
/// a known reason with another member of `answers`, `owner` and one this version
/// does not know, as a later version that moved it or added one would write, each
/// with `instance` and with the line that this version writes back, which keeps
/// the member; and on two `answers` that is no member's name, an object and
/// `Owner`, each with the line written back with its reason's own member.
///
/// Expected behavior:
/// - each of the six lines differs from its line written back, is read, and is
///   written back as that line, which is itself written back byte for byte.
#[test]
fn every_newer_problem_is_written_back_without_what_it_added() {
    assert_eq!(newer_written_back::<Problem>(PROBLEM_NEWER), Ok(6));
}

/// Every invalid problem is refused, in the words that its example states.
///
/// Scenario: twelve problems that every language must refuse, each with
/// `because`, a sentence that says why, and `rust`, what this crate's reader
/// says: among them a status given as a string, as a success's and with a
/// fraction; no type, or an empty one; no title; a known reason under another
/// code, or without a key it declares; a rule given as `null`; a member given
/// twice; and the problem given as a list.
///
/// Expected behavior:
/// - each of the twelve has a `because` that ends with a full stop;
/// - each is refused, and the reader's words, without the place in the line,
///   are its `rust`.
#[test]
fn every_invalid_problem_is_refused_for_its_reason() {
    assert_eq!(refused::<Problem>(PROBLEM_INVALID), Ok(12));
}

/// The problems of the examples, each read as JSON where it is an object: every line of
/// `valid.ndjson`, and each `example` and `written_back` of `newer.json` and `invalid.json`.
fn examples() -> Vec<serde_json::Map<String, serde_json::Value>> {
    let lines = PROBLEM_VALID.lines().map(str::to_owned);
    let cases = [PROBLEM_NEWER, PROBLEM_INVALID]
        .into_iter()
        .filter_map(|cases| serde_json::from_str::<Vec<serde_json::Value>>(cases).ok())
        .flatten()
        .flat_map(|case| {
            ["example", "written_back"]
                .into_iter()
                .filter_map(move |key| {
                    (case.get(key))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned)
                })
        });
    (lines.chain(cases))
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect()
}

/// Every example of a problem whose reason the registry holds carries that reason's message as
/// its title and that reason's fix, as the plane gives them, so that the SDKs, which read the same
/// files, read the plane's words.
///
/// Scenario: each problem of the examples that every language reads, valid, newer and invalid,
/// that is a JSON object and names a reason of `Reason::ALL`.
///
/// Expected behavior:
/// - its `title`, where it is a text, is its reason's message;
/// - its `fix`, where it is a text, is its reason's fix;
/// - the examples hold twenty-eight such fixes, of the valid, the newer and the invalid problems,
///   `turn_ended`'s among them.
#[test]
fn every_example_of_a_known_reason_carries_its_message_and_its_fix() {
    let mut fixed = Vec::new();
    for problem in examples() {
        let named = problem.get("reason").and_then(serde_json::Value::as_str);
        let Some(reason) = Reason::ALL
            .iter()
            .find(|reason| Some(reason.name()) == named)
        else {
            continue;
        };
        if let Some(title) = problem.get("title").and_then(serde_json::Value::as_str) {
            assert_eq!(title, reason.message(), "{problem:?}");
        }
        if let Some(fix) = problem.get("fix").and_then(serde_json::Value::as_str) {
            assert_eq!(fix, reason.fix(), "{problem:?}");
            fixed.push(reason.name());
        }
    }
    assert_eq!(fixed.len(), 28, "{fixed:?}");
    assert!(fixed.contains(&"turn_ended"), "{fixed:?}");
}

/// Returns the refusal that `reason`'s constructor makes, each text it takes given as `one`; none
/// for a reason this list does not name, which fails the test that asks for it.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each reason of the registry, by a match the compiler holds whole"
)]
pub(super) fn refusal_for(reason: Reason, one: &Text) -> Option<Refusal> {
    match reason {
        Reason::UnknownCommand => Some(Refusal::unknown_command(one)),
        Reason::UnknownOption => Some(Refusal::unknown_option(one)),
        Reason::MissingOption => Some(Refusal::missing_option(one)),
        Reason::InvalidValue => Some(Refusal::invalid_value(one, one, one)),
        Reason::InvalidUsage => Some(Refusal::invalid_usage(one)),
        Reason::UnknownName => Some(Refusal::unknown_name(one)),
        Reason::TimedOut => Some(Refusal::timed_out()),
        Reason::InvalidSetting => Some(Refusal::invalid_setting(one, one, one)),
        Reason::InternalError => Some(Refusal::internal_error()),
        Reason::IdConflict => Some(Refusal::id_conflict(Some(one))),
        Reason::Pair => Some(Refusal::pair()),
        Reason::TurnEnded => Some(Refusal::turn_ended()),
        Reason::Repeat => Some(Refusal::repeat(one, &munus_wire::Natural::from(1))),
        Reason::NotHolder => Some(Refusal::not_holder()),
        Reason::NotCustodian => Some(Refusal::not_custodian()),
        Reason::NotOwed => Some(Refusal::not_owed()),
        Reason::NoSuchTurn => Some(Refusal::no_such_turn()),
        Reason::NotHeld => Some(Refusal::not_held()),
        Reason::FetchUnnamed => Some(Refusal::fetch_unnamed()),
        Reason::Unauthenticated => Some(Refusal::unauthenticated()),
        Reason::ForeignHost => Some(Refusal::foreign_host()),
        Reason::UnknownRoute => Some(Refusal::unknown_route(one)),
        Reason::WrongMethod => Some(Refusal::wrong_method(one)),
        Reason::TooLarge => Some(Refusal::too_large(one)),
        Reason::Malformed => Some(Refusal::malformed(one)),
        Reason::UnknownSpace => Some(Refusal::unknown_space(one)),
        Reason::NotBuilt => Some(Refusal::not_built(one)),
        Reason::Unavailable => Some(Refusal::unavailable()),
        Reason::Busy => Some(Refusal::busy()),
        Reason::BuiltIn => Some(Refusal::built_in()),
        Reason::PortTaken => Some(Refusal::port_taken()),
        Reason::DataUnusable => Some(Refusal::data_unusable()),
        Reason::StoreUnopened => Some(Refusal::store_unopened()),
        Reason::VolumeFull => Some(Refusal::volume_full()),
        Reason::NoSession => Some(Refusal::no_session(one)),
        Reason::NotRunning => Some(Refusal::not_running(one)),
        Reason::NothingToWaitOn => Some(Refusal::nothing_to_wait_on(one)),
        Reason::NothingToSendAgain => Some(Refusal::nothing_to_send_again(one)),
        Reason::Unsure => Some(Refusal::unsure(one)),
        Reason::TokenUnreadable => Some(Refusal::token_unreadable(one)),
        Reason::KeyUnusable => Some(Refusal::key_unusable(one)),
        Reason::Closed => Some(Refusal::closed()),
        Reason::NotEligible => Some(Refusal::not_eligible()),
        Reason::Undeclared => Some(Refusal::undeclared(std::slice::from_ref(one))),
        Reason::NoPower => Some(Refusal::no_power()),
        Reason::Chartered => Some(Refusal::chartered(one)),
        Reason::LimitChartered => Some(Refusal::limit_chartered(one)),
        Reason::SettingsRefused => Some(Refusal::settings_refused(one, one, one)),
        Reason::DoorUnreachable => Some(Refusal::door_unreachable(one, one)),
        Reason::TokenRefused => Some(Refusal::token_refused(one)),
        Reason::KeysUnavailable => Some(Refusal::keys_unavailable(one)),
        Reason::Superseded => Some(Refusal::superseded()),
        Reason::StoreUntrusted => Some(Refusal::store_untrusted(one)),
        Reason::SchemaUnmigrated => Some(Refusal::schema_unmigrated(one, one)),
        Reason::SchemaLocked => Some(Refusal::schema_locked(one, one)),
        Reason::DatabaseRefused => Some(Refusal::database_refused(one)),
        Reason::AnchorUnmatched => Some(Refusal::anchor_unmatched(one, one)),
        Reason::AnchorBehind => Some(Refusal::anchor_behind(one, (one, one), (one, one))),
        Reason::EraBehind => Some(Refusal::era_behind(one, one)),
        Reason::CharterRefused => Some(Refusal::charter_refused(one, one)),
        Reason::LimitRefused => Some(Refusal::limit_refused(one, one)),
        Reason::Rate => Some(Refusal::rate()),
        Reason::Burst => Some(Refusal::burst()),
        Reason::Hops => Some(Refusal::hops()),
        Reason::Cap => Some(Refusal::cap()),
        Reason::Share => Some(Refusal::share()),
        Reason::SelectionCap => Some(Refusal::selection_cap(one)),
        Reason::SelectionRepeats => Some(Refusal::selection_repeats(one)),
        Reason::LineBelowOne => Some(Refusal::line_below_one()),
        Reason::LineOverOneCopy => Some(Refusal::line_over_one_copy()),
        Reason::LinePastCopies => Some(Refusal::line_past_copies()),
        Reason::MoreCopiesThanPlaces => Some(Refusal::more_copies_than_places()),
        Reason::Full => Some(Refusal::full(std::slice::from_ref(one))),
        Reason::Gated => Some(Refusal::gated()),
        Reason::Taken => Some(Refusal::taken()),
        Reason::Revoked => Some(Refusal::revoked()),
        Reason::OneCopyEach => Some(Refusal::one_copy_each()),
        Reason::NotARegistration => Some(Refusal::not_a_registration()),
        Reason::CapacityEnded => Some(Refusal::capacity_ended(std::slice::from_ref(one))),
        Reason::NoSuchFact => Some(Refusal::no_such_fact()),
        Reason::NoChange => Some(Refusal::no_change()),
        Reason::NoOffer => Some(Refusal::no_offer()),
        Reason::CancelTheRoot => Some(Refusal::cancel_the_root()),
        Reason::NotSetAside => Some(Refusal::not_set_aside()),
        Reason::ReasonClass => Some(Refusal::reason_class()),
        Reason::AnswerACopy => Some(Refusal::answer_a_copy()),
        Reason::NotAnAsk => Some(Refusal::not_an_ask()),
        Reason::NotAsked => Some(Refusal::not_asked()),
        Reason::NotDistinct => Some(Refusal::not_distinct()),
        Reason::TurnUnnamed => Some(Refusal::turn_unnamed()),
        Reason::ParentWithoutTurn => Some(Refusal::parent_without_turn()),
        Reason::NotFetched => Some(Refusal::not_fetched()),
        Reason::ParentUnnamed => Some(Refusal::parent_unnamed()),
        Reason::OverBudget => Some(Refusal::over_budget(one)),
        Reason::Overrun => Some(Refusal::overrun()),
        Reason::BudgetWithoutTask => Some(Refusal::budget_without_task()),
        Reason::UndeclaredMeter => Some(Refusal::undeclared_meter()),
        Reason::NegativeCost => Some(Refusal::negative_cost()),
        Reason::NoServer => Some(Refusal::no_server()),
        Reason::NoCredential => Some(Refusal::no_credential()),
        Reason::CredentialUnusable => Some(Refusal::credential_unusable(one, one)),
        Reason::CredentialRefused => Some(Refusal::credential_refused(one)),
        Reason::AgentUnfit => Some(Refusal::agent_unfit(one, one)),
        Reason::StoreAhead => Some(Refusal::store_ahead(one, one, one)),
        Reason::EmptySelection => Some(Refusal::empty_selection()),
        Reason::AboutOnASelection => Some(Refusal::about_on_a_selection()),
        Reason::CopiesOnASelection => Some(Refusal::copies_on_a_selection()),
        Reason::PlanDigest => Some(Refusal::plan_digest()),
        Reason::PlanEnded => Some(Refusal::plan_ended(one)),
        Reason::ServerUntrusted => Some(Refusal::server_untrusted(one)),
        Reason::ServerNotPlain => Some(Refusal::server_not_plain(one, Some(one))),
        Reason::CopyUnwritten => Some(Refusal::copy_unwritten(one)),
        Reason::StoreUncopied => Some(Refusal::store_uncopied(one)),
        Reason::RestoreMoved => {
            let place = munus_wire::RestorePlace::Directory(one.clone());
            let now = munus_wire::RestorePlan::new(place, [0; 32]);
            let planned = munus_wire::Digest::new(&format!("sha256:{}", "0".repeat(64))).ok()?;
            now.moved(&planned).ok()
        }
        Reason::CopyUnfit => Some(Refusal::copy_unfit_of_another_kind()),
        Reason::StoreUnrestored => Some(Refusal::store_unrestored(one)),
        _ => None,
    }
}

/// A problem's type is the permanent address of its reason, one for each reason.
///
/// Scenario: a problem made from a refusal of each reason of the registry, at
/// the status 409, its constructor given texts of one letter; a reason that
/// this test does not name has no refusal, and fails it.
///
/// Expected behavior:
/// - each problem's type is `Problem::PAGES` then its reason's name, and nothing after;
/// - no two reasons share an address;
/// - the addresses lie under the project's permanent base, `https://w3id.org/munus/reasons/`.
#[test]
fn a_problem_s_type_is_the_address_of_its_reason_s_page() {
    let one = Text::new("x").unwrap();
    let mut pages = Vec::new();
    for reason in Reason::ALL {
        let refusal = refusal_for(*reason, &one);
        let page = Problem::new(refusal.unwrap(), 409, None)
            .unwrap()
            .page()
            .clone();
        assert_eq!(
            page.as_str(),
            format!("{}{}", Problem::PAGES, reason.name())
        );
        assert!(!pages.contains(&page), "{page:?}");
        pages.push(page);
    }
    assert_eq!(Problem::PAGES, "https://w3id.org/munus/reasons/");
}

/// Every reason's address leads to its page in the tree: the address less its base is the name of
/// a page under `docs/reasons/`.
///
/// Scenario: the address that `describe <reason>` names for each reason of `Reason::ALL`, the one
/// a problem's `type` gives. The permanent base redirects to the repository's `docs/reasons/`, so
/// what follows the base must name a page there, with nothing after it. The test reads the tree,
/// and opens no connection.
///
/// Expected behavior:
/// - each address is `Problem::PAGES` then the reason's name, and nothing after;
/// - `docs/reasons/<name>.md` is a file of the tree for each.
#[test]
fn every_reason_s_address_leads_to_its_page_in_the_tree() {
    let pages = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs")
        .join("reasons");
    for reason in Reason::ALL {
        let entry = ReasonEntry::from(*reason).paged();
        let address = entry.page().unwrap_or_default();
        let name = address.strip_prefix(Problem::PAGES).unwrap_or_default();
        assert_eq!(name, reason.name(), "{address}");
        assert!(pages.join(format!("{name}.md")).is_file(), "{address}");
    }
}

/// A problem carries the refusal it was made from, its message as its title, and the rule.
///
/// Scenario: a refusal of an option's value, with its three declared keys,
/// made into a problem at the status 400 with no rule; and the plane's refusal
/// by the limit for a pair, at 409, with the guard's name as its rule.
///
/// Expected behavior:
/// - the first is written as its page, the status 400, the refusal's message
///   as `title`, its code `usage`, its reason, who can clear it, `caller`, its
///   details and its fix, in that order, and no rule;
/// - read back, it is the same problem, and carries the same refusal;
/// - the second carries the code `refused` and the rule `limit for a pair`.
#[test]
fn a_problem_carries_the_refusal_it_was_made_from_and_the_rule() {
    let texts = ["--port", "http", "a whole number"].map(|text| Text::new(text).unwrap());
    let refusal = Refusal::invalid_value(&texts[0], &texts[1], &texts[2]);
    let problem = Problem::new(refusal.clone(), 400, None).unwrap();
    assert_eq!(
        serde_json::to_value(&problem).unwrap(),
        json!({
            "type": format!("{}invalid_value", Problem::PAGES),
            "status": 400,
            "title": refusal.message(),
            "code": "usage",
            "reason": "invalid_value",
            "answers": "caller",
            "details": { "option": "--port", "value": "http", "expected": "a whole number" },
            "fix": refusal.fix()
        })
    );
    let line = serde_json::to_string(&problem).unwrap();
    let read: Problem = serde_json::from_str(&line).unwrap();
    assert_eq!(read, problem);
    assert_eq!(read.refusal(), &refusal);
    let rule = Text::new("limit for a pair").unwrap();
    let pair = Problem::new(Refusal::pair(), 409, Some(rule.clone())).unwrap();
    assert_eq!(pair.refusal().code(), Code::Refused);
    assert_eq!(pair.rule(), Some(&rule));
}

/// A refusal of another act under an id says what the act recorded there opened, or that it
/// opened nothing, and is read back as it was made.
///
/// Scenario: the plane's refusal `id_conflict` (§8.1, step 2; §9, clause 3), made twice into a
/// problem at 409: once over a recorded act that opened the task `task-1`, and once over one that
/// opened and holds nothing.
///
/// Expected behavior:
/// - the first's details are `{"recorded":"task-1"}`, and the second's `{"recorded":null}`;
/// - each, written and read back, is the same problem.
#[test]
fn an_id_conflict_says_what_the_act_recorded_opened_or_that_it_opened_nothing() {
    let opened = Text::new("task-1").unwrap();
    for (recorded, details) in [
        (Some(&opened), json!({ "recorded": "task-1" })),
        (None, json!({ "recorded": null })),
    ] {
        let problem = Problem::new(Refusal::id_conflict(recorded), 409, None).unwrap();
        let line = serde_json::to_string(&problem).unwrap();

        let read: Problem = serde_json::from_str(&line).unwrap();

        assert_eq!(json!(problem.refusal().details()), details);
        assert_eq!(read, problem);
    }
}

/// A problem's status is that of an HTTP answer that refuses, from 400 to 599.
///
/// Scenario: the plane's refusal of a turn that has ended, made into a problem
/// at the statuses 200, 399, 400, 409, 599 and 600.
///
/// Expected behavior:
/// - at 400, 409 and 599 the problem is made, with that status;
/// - at 200, 399 and 600 the constructor refuses with `Error::NotAStatus`.
#[test]
fn a_problem_s_status_is_that_of_an_answer_that_refuses() {
    for status in [400, 409, 599] {
        let problem = Problem::new(Refusal::turn_ended(), status, None).unwrap();
        assert_eq!(problem.status(), status);
    }
    for status in [200, 399, 600] {
        assert_eq!(
            Problem::new(Refusal::turn_ended(), status, None),
            Err(Error::NotAStatus),
            "{status}"
        );
    }
}
