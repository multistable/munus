// SPDX-License-Identifier: Apache-2.0
//! The registry's tests: each member's name, code, texts, details and constructor.

use std::collections::BTreeSet;

use super::Reason;
use crate::{Code, Name, Natural, Refusal, RestorePlace, RestorePlan, Text, Unusable};

/// Returns `text` as a [`Text`].
fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// Every text of the registry is a `Text`, and every declared key a `Name`.
///
/// Scenario: every reason of `Reason::ALL`, with its message, its causes, its fix
/// and the keys of its details with their meanings; and every code of
/// `Code::ALL`, with its meaning.
///
/// Expected behavior:
/// - each reason's message, causes and fix is a `Text`;
/// - each declared key is a `Name`, and its meaning a `Text`;
/// - each code's meaning is a `Text`.
#[test]
fn every_text_of_the_registry_is_a_text_and_every_declared_key_a_name() {
    for reason in Reason::ALL {
        for registered in [reason.message(), reason.causes(), reason.fix()] {
            assert!(Text::new(registered).is_ok(), "{reason:?}");
        }
        for (key, meaning) in reason.details() {
            assert!(
                Name::new(key).is_ok() && Text::new(meaning).is_ok(),
                "{reason:?}"
            );
        }
    }
    for code in Code::ALL {
        assert!(Text::new(code.meaning()).is_ok(), "{code:?}");
    }
}

/// The members of the sum as its derived schema lists them, each with its
/// description: every member that the compiler knows, whether or not
/// [`Reason::ALL`] holds it.
fn members_in_the_schema() -> Vec<(String, String)> {
    let schema = serde_json::to_value(schemars::schema_for!(Reason)).unwrap();
    schema["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            let name = member["const"].as_str().unwrap().to_owned();
            let description = member["description"].as_str().unwrap().to_owned();
            (name, description)
        })
        .collect()
}

/// `refusal`, of the rate or the burst, with the line it is past and from when the guard admits it.
fn windowed(refusal: &Refusal) -> Refusal {
    refusal.at_line(&text("l"), Some(Natural::from(1)))
}

/// A refusal made by each reason's constructor, by a match that the
/// compiler holds whole.
#[expect(
    clippy::too_many_lines,
    reason = "one arm for each reason of the registry, by a match the compiler holds whole"
)]
fn made(reason: Reason) -> Refusal {
    let one = text("1");
    match reason {
        Reason::UnknownCommand => Refusal::unknown_command(&text("c")),
        Reason::UnknownOption => Refusal::unknown_option(&text("o")),
        Reason::MissingOption => Refusal::missing_option(&text("o")),
        Reason::InvalidValue => Refusal::invalid_value(&text("o"), &text("v"), &text("e")),
        Reason::InvalidUsage => Refusal::invalid_usage_with(&text("u"), &text("o")),
        Reason::UnknownName => Refusal::unknown_name(&text("n")),
        Reason::TimedOut => Refusal::timed_out(),
        Reason::InvalidSetting => Refusal::invalid_setting(&text("s"), &text("v"), &text("e")),
        Reason::InternalError => Refusal::internal_error(),
        Reason::IdConflict => Refusal::id_conflict(Some(&text("t"))),
        Reason::Pair => Refusal::pair().at_line(&text("l"), None),
        Reason::TurnEnded => Refusal::turn_ended(),
        Reason::Repeat => Refusal::repeat(&text("r/k"), &Natural::from(2)),
        Reason::NotHolder => Refusal::not_holder(),
        Reason::NotCustodian => Refusal::not_custodian(),
        Reason::NotOwed => Refusal::not_owed(),
        Reason::NoSuchTurn => Refusal::no_such_turn(),
        Reason::NotHeld => Refusal::not_held(),
        Reason::FetchUnnamed => Refusal::fetch_unnamed(),
        Reason::Unauthenticated => Refusal::unauthenticated(),
        Reason::ForeignHost => Refusal::foreign_host(),
        Reason::UnknownRoute => Refusal::unknown_route(&text("/v")),
        Reason::WrongMethod => Refusal::wrong_method(&text("GET")),
        Reason::TooLarge => Refusal::too_large(&text("1")),
        Reason::Malformed => Refusal::malformed(&text("s")),
        Reason::UnknownSpace => Refusal::unknown_space(&text("s")),
        Reason::NotBuilt => Refusal::not_built(&text("s")),
        Reason::Unavailable => Refusal::unavailable(),
        Reason::Busy => Refusal::busy(),
        Reason::BuiltIn => Refusal::built_in(),
        Reason::PortTaken => Refusal::port_taken_at(&text("listen.port")),
        Reason::DataUnusable => Refusal::data_unusable_for(Unusable::Shared),
        Reason::StoreUnopened => Refusal::store_unopened(),
        Reason::VolumeFull => Refusal::volume_full(),
        Reason::NoSession => Refusal::no_session(&text("k")),
        Reason::NotRunning => Refusal::not_running(&text("s")),
        Reason::NothingToWaitOn => Refusal::nothing_to_wait_on(&text("i")),
        Reason::NothingToSendAgain => Refusal::nothing_to_send_again(&text("i")),
        Reason::Unsure => Refusal::unsure(&text("i")),
        Reason::TokenUnreadable => Refusal::token_unreadable(&text("p")),
        Reason::KeyUnusable => Refusal::key_unusable(&text("k")),
        Reason::Closed => Refusal::closed(),
        Reason::NotEligible => Refusal::not_eligible(),
        Reason::Undeclared => Refusal::undeclared_at(&text("r/k"), &[text("agent")]),
        Reason::NoPower => Refusal::no_power(),
        Reason::Chartered => Refusal::chartered(&text("agent")),
        Reason::LimitChartered => Refusal::limit_chartered(&text("rate")),
        Reason::SettingsRefused => {
            Refusal::settings_refused(&text("listen.address"), &text("file"), &text("c"))
        }
        Reason::DoorUnreachable => {
            Refusal::door_unreachable(&text("https://door.example/bell"), &text("w"))
        }
        Reason::TokenRefused => Refusal::token_refused(&text("audience")),
        Reason::KeysUnavailable => Refusal::keys_unavailable(&text("platform")),
        Reason::Superseded => Refusal::superseded(),
        Reason::StoreUntrusted => Refusal::store_untrusted(&text("c")),
        Reason::SchemaUnmigrated => Refusal::schema_unmigrated(&text("5"), &text("6")),
        Reason::SchemaLocked => Refusal::schema_locked(&text("munus"), &text("30")),
        Reason::DatabaseRefused => Refusal::database_refused(&text("c")),
        Reason::AnchorUnmatched => Refusal::anchor_unmatched(&text("dev"), &text("/var/lib/munus")),
        Reason::AnchorBehind => Refusal::anchor_behind(&text("dev"), (&one, &one), (&one, &one)),
        Reason::EraBehind => Refusal::era_behind(&text("0"), &text("1")),
        Reason::CharterRefused => Refusal::charter_refused(&text("agent"), &text("c")),
        Reason::LimitRefused => Refusal::limit_refused(&text("rate"), &text("c")),
        Reason::Rate => windowed(&Refusal::rate()),
        Reason::Burst => windowed(&Refusal::burst()),
        Reason::Hops => Refusal::hops(),
        Reason::Cap => Refusal::cap(),
        Reason::Share => Refusal::share(),
        Reason::SelectionCap => Refusal::selection_cap(&text("2")),
        Reason::SelectionRepeats => Refusal::selection_repeats(&text("r/k")),
        Reason::LineBelowOne => Refusal::line_below_one(),
        Reason::LineOverOneCopy => Refusal::line_over_one_copy(),
        Reason::LinePastCopies => Refusal::line_past_copies(),
        Reason::MoreCopiesThanPlaces => Refusal::more_copies_than_places(),
        Reason::Full => Refusal::full(&[text("runtime")]),
        Reason::Gated => Refusal::gated(),
        Reason::Taken => Refusal::taken(),
        Reason::Revoked => Refusal::revoked(),
        Reason::OneCopyEach => Refusal::one_copy_each(),
        Reason::NotARegistration => Refusal::not_a_registration(),
        Reason::CapacityEnded => Refusal::capacity_ended(&[text("hold-2")]),
        Reason::NoSuchFact => Refusal::no_such_fact(),
        Reason::NoChange => Refusal::no_change(),
        Reason::NoOffer => Refusal::no_offer(),
        Reason::CancelTheRoot => Refusal::cancel_the_root(),
        Reason::NotSetAside => Refusal::not_set_aside(),
        Reason::ReasonClass => Refusal::reason_class(),
        Reason::AnswerACopy => Refusal::answer_a_copy(),
        Reason::NotAnAsk => Refusal::not_an_ask(),
        Reason::NotAsked => Refusal::not_asked(),
        Reason::NotDistinct => Refusal::not_distinct(),
        Reason::TurnUnnamed => Refusal::turn_unnamed(),
        Reason::ParentWithoutTurn => Refusal::parent_without_turn(),
        Reason::NotFetched => Refusal::not_fetched(),
        Reason::ParentUnnamed => Refusal::parent_unnamed(),
        Reason::OverBudget => Refusal::over_budget(&text("4")),
        Reason::Overrun => Refusal::overrun(),
        Reason::BudgetWithoutTask => Refusal::budget_without_task(),
        Reason::UndeclaredMeter => Refusal::undeclared_meter(),
        Reason::NegativeCost => Refusal::negative_cost(),
        Reason::NoServer => Refusal::no_server(),
        Reason::NoCredential => Refusal::no_credential(),
        Reason::CredentialUnusable => Refusal::credential_unusable(&text("s"), &text("w")),
        Reason::AgentUnfit => Refusal::agent_unfit(&text("w"), &text("n")),
        Reason::CredentialRefused => Refusal::credential_refused(&text("s")),
        Reason::StoreAhead => Refusal::store_ahead(&text("schema"), &text("14"), &text("13")),
        Reason::EmptySelection => Refusal::empty_selection(),
        Reason::AboutOnASelection => Refusal::about_on_a_selection(),
        Reason::CopiesOnASelection => Refusal::copies_on_a_selection(),
        Reason::PlanDigest => Refusal::plan_digest(),
        Reason::PlanEnded => Refusal::plan_ended(&text("passed")),
        Reason::ServerUntrusted => Refusal::server_untrusted(&text("certificate")),
        Reason::ServerNotPlain => Refusal::server_not_plain(&text("k"), Some(&text("s"))),
        Reason::CopyUnwritten => Refusal::copy_unwritten(&text("exists")),
        Reason::StoreUncopied => Refusal::store_uncopied(&text("behind")),
        Reason::RestoreMoved => {
            let plan = RestorePlan::new(RestorePlace::Directory(text("d")), [0; 32]);
            Refusal::restore_moved(&one, &one, plan.store().unwrap())
        }
        Reason::CopyUnfit => {
            Refusal::copy_unfit_of_another_release(&Natural::from(12), &Natural::from(13))
        }
        Reason::StoreUnrestored => Refusal::store_unrestored(&text("locked")),
    }
}

/// `Reason::ALL` holds every member of the sum once, in the sum's order.
///
/// Scenario: the names of `Reason::ALL`, beside the members of the sum as the
/// schema derived from `Reason` lists them, which are every member the compiler
/// knows.
///
/// Expected behavior:
/// - the two lists are equal, name for name and in order.
#[test]
fn the_list_holds_every_member_of_the_sum_once_and_in_its_order() {
    let listed: Vec<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
    let in_the_schema: Vec<String> = members_in_the_schema()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(listed, in_the_schema);
}

/// No two reasons share a name.
///
/// Scenario: the members of `Reason` as the schema derived from it lists them.
///
/// Expected behavior:
/// - no name is given twice.
#[test]
fn no_two_reasons_share_a_name() {
    let names: Vec<String> = members_in_the_schema()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let distinct: BTreeSet<&String> = names.iter().collect();
    assert_eq!(
        distinct.len(),
        names.len(),
        "a name is given twice: {names:?}"
    );
}

/// Each reason's description in the schema is its message.
///
/// Scenario: each reason of `Reason::ALL`, beside the member at its place in the
/// schema derived from `Reason`.
///
/// Expected behavior:
/// - each member's description is its reason's message.
#[test]
fn each_member_s_description_in_the_schema_is_its_message() {
    for (reason, (_, description)) in Reason::ALL.iter().zip(members_in_the_schema()) {
        assert_eq!(description, reason.message(), "{reason:?}");
    }
}

/// A reason is spelt on the wire as its name.
///
/// Scenario: every reason of `Reason::ALL`, written as JSON and read back.
///
/// Expected behavior:
/// - each is written as the text of its name;
/// - each is read back as the same reason.
#[test]
fn a_reason_is_spelt_on_the_wire_as_its_name() {
    for reason in Reason::ALL {
        let spelt = serde_json::to_value(reason).unwrap();
        assert_eq!(spelt, reason.name(), "{reason:?}");
        let read: Reason = serde_json::from_value(spelt).unwrap();
        assert_eq!(read, *reason);
    }
}

/// Each reason has its one code.
///
/// Scenario: every reason of `Reason::ALL`, with its code.
///
/// Expected behavior:
/// - the forty-three reasons have, in order: `unknown_command`, `unknown_option`, `missing_option`,
///   `invalid_value` and `invalid_usage` the code `usage`; `unknown_name` the code `not_found`;
///   `timed_out` the code `transient`; `invalid_setting` the code `usage`; `internal_error` the
///   code `generic`; the plane's `id_conflict`, `pair`, `turn_ended`, `repeat`, `not_holder`,
///   `not_custodian`, `not_owed`, `no_such_turn`, `not_held` and `fetch_unnamed` the code
///   `refused`; the HTTP API's `unauthenticated` the code `unauthenticated`, `foreign_host` and
///   `wrong_method` the code `usage`, `unknown_route` the code `not_found`, `too_large` and
///   `malformed` the code `invalid_input`, `unknown_space` the code `not_found`, `not_built` the
///   code `generic`, and `unavailable` and `busy` the code `transient`; the plane's `built_in` the
///   code `refused`; a server's start's `port_taken`, `data_unusable`, `store_unopened` and
///   `volume_full` the code `generic`; and a leaf's `no_session` the code `not_found`,
///   `not_running` the code `generic`, `unsure` the code `transient`, and `token_unreadable` and
///   `key_unusable` the code `generic`; and the plane's `closed`, `not_eligible`, `undeclared`,
///   `no_power` and `superseded` the code `refused`; and a start's `store_ahead` the code
///   `generic`; and the plane's `empty_selection`, `about_on_a_selection` and
///   `copies_on_a_selection`, of a selection's shape, the code `invalid_input`; and an apply's
///   `plan_digest` and `plan_ended` the code `refused`; and the command line's `server_untrusted`
///   the code `generic`, and its `server_not_plain` the code `usage`; and a backup's
///   `copy_unwritten` and `store_uncopied` the code `generic`; and a start's `anchor_behind`
///   and `era_behind` the code `generic`; and a restore's `restore_moved`, `copy_unfit` and
///   `store_unrestored` the code `generic`.
#[expect(
    clippy::too_many_lines,
    reason = "one pair for each reason of the registry, in its order"
)]
#[test]
fn each_reason_has_its_one_code() {
    let pairs: Vec<(&str, Code)> = Reason::ALL
        .iter()
        .map(|reason| (reason.name(), reason.code()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("unknown_command", Code::Usage),
            ("unknown_option", Code::Usage),
            ("missing_option", Code::Usage),
            ("invalid_value", Code::Usage),
            ("invalid_usage", Code::Usage),
            ("unknown_name", Code::NotFound),
            ("timed_out", Code::Transient),
            ("invalid_setting", Code::Usage),
            ("internal_error", Code::Generic),
            ("id_conflict", Code::Refused),
            ("pair", Code::Refused),
            ("turn_ended", Code::Refused),
            ("repeat", Code::Refused),
            ("not_holder", Code::Refused),
            ("not_custodian", Code::Refused),
            ("not_owed", Code::Refused),
            ("no_such_turn", Code::Refused),
            ("not_held", Code::Refused),
            ("fetch_unnamed", Code::Refused),
            ("unauthenticated", Code::Unauthenticated),
            ("foreign_host", Code::Usage),
            ("unknown_route", Code::NotFound),
            ("wrong_method", Code::Usage),
            ("too_large", Code::InvalidInput),
            ("malformed", Code::InvalidInput),
            ("unknown_space", Code::NotFound),
            ("not_built", Code::Generic),
            ("unavailable", Code::Transient),
            ("busy", Code::Transient),
            ("built_in", Code::Refused),
            ("port_taken", Code::Generic),
            ("data_unusable", Code::Generic),
            ("store_unopened", Code::Generic),
            ("volume_full", Code::Generic),
            ("no_session", Code::NotFound),
            ("not_running", Code::Generic),
            ("nothing_to_wait_on", Code::NotFound),
            ("nothing_to_send_again", Code::NotFound),
            ("unsure", Code::Transient),
            ("token_unreadable", Code::Generic),
            ("key_unusable", Code::Generic),
            ("closed", Code::Refused),
            ("not_eligible", Code::Refused),
            ("undeclared", Code::Refused),
            ("no_power", Code::Refused),
            ("chartered", Code::Refused),
            ("limit_chartered", Code::Refused),
            ("settings_refused", Code::Generic),
            ("door_unreachable", Code::InvalidInput),
            ("token_refused", Code::Unauthenticated),
            ("keys_unavailable", Code::Transient),
            ("superseded", Code::Refused),
            ("store_untrusted", Code::Generic),
            ("schema_unmigrated", Code::Generic),
            ("schema_locked", Code::Transient),
            ("database_refused", Code::Generic),
            ("anchor_unmatched", Code::Generic),
            ("charter_refused", Code::Generic),
            ("limit_refused", Code::Generic),
            ("rate", Code::Refused),
            ("burst", Code::Refused),
            ("hops", Code::Refused),
            ("cap", Code::Refused),
            ("share", Code::Refused),
            ("selection_cap", Code::Refused),
            ("selection_repeats", Code::InvalidInput),
            ("line_below_one", Code::InvalidInput),
            ("line_over_one_copy", Code::InvalidInput),
            ("line_past_copies", Code::InvalidInput),
            ("more_copies_than_places", Code::InvalidInput),
            ("full", Code::Refused),
            ("gated", Code::Refused),
            ("taken", Code::Refused),
            ("revoked", Code::Refused),
            ("one_copy_each", Code::Refused),
            ("not_a_registration", Code::Refused),
            ("capacity_ended", Code::Refused),
            ("no_such_fact", Code::Refused),
            ("no_change", Code::Refused),
            ("no_offer", Code::Refused),
            ("cancel_the_root", Code::Refused),
            ("not_set_aside", Code::Refused),
            ("reason_class", Code::InvalidInput),
            ("answer_a_copy", Code::Refused),
            ("not_an_ask", Code::Refused),
            ("not_asked", Code::Refused),
            ("not_distinct", Code::Refused),
            ("turn_unnamed", Code::Refused),
            ("parent_without_turn", Code::InvalidInput),
            ("not_fetched", Code::Refused),
            ("parent_unnamed", Code::Refused),
            ("over_budget", Code::Refused),
            ("overrun", Code::Refused),
            ("budget_without_task", Code::InvalidInput),
            ("undeclared_meter", Code::Refused),
            ("negative_cost", Code::InvalidInput),
            ("no_server", Code::Usage),
            ("no_credential", Code::Usage),
            ("credential_unusable", Code::Generic),
            ("credential_refused", Code::Unauthenticated),
            ("agent_unfit", Code::Generic),
            ("store_ahead", Code::Generic),
            ("empty_selection", Code::InvalidInput),
            ("about_on_a_selection", Code::InvalidInput),
            ("copies_on_a_selection", Code::InvalidInput),
            ("plan_digest", Code::Refused),
            ("plan_ended", Code::Refused),
            ("server_untrusted", Code::Generic),
            ("server_not_plain", Code::Usage),
            ("copy_unwritten", Code::Generic),
            ("store_uncopied", Code::Generic),
            ("anchor_behind", Code::Generic),
            ("era_behind", Code::Generic),
            ("restore_moved", Code::Generic),
            ("copy_unfit", Code::Generic),
            ("store_unrestored", Code::Generic),
        ]
    );
}

/// Each reason's constructor gives the details its reason declares, and the
/// registry's texts.
///
/// Scenario: a refusal made by the constructor of each reason of `Reason::ALL`,
/// each given texts of one letter, through a match that the compiler holds whole.
///
/// Expected behavior:
/// - the refusal's details hold its reason's declared keys, in their order, then
///   those its entry says it also carries, `Reason::also`, and no other;
/// - `port_taken`'s other constructor, which names no setting, carries its declared
///   keys alone, as its entry's meaning of `setting` allows;
/// - `data_unusable`'s other constructor, which names no cause, carries nothing;
/// - `server_not_plain` given no server carries `key` alone, as its entry's meaning of `server`
///   allows;
/// - `undeclared`'s constructor for an act other than a send carries `nearest` and no
///   `address`, as its entry's meaning of `address` allows;
/// - `invalid_usage`, which carries at most one of its keys beyond `usage`, the cause where there
///   is one, carries `usage` and `option`, `usage` and `words`, `usage` and `characters`, or `usage`
///   alone, by its four constructors, as its entry's meaning of each allows;
/// - `copy_unfit` carries `why` with `holds` and `reads`, `why` alone, or `why` with `copy` and
///   `now`, by its three constructors, as its entry's meaning of each allows;
/// - the refusal's code is its reason's;
/// - the refusal's message and fix are its reason's.
#[test]
fn each_constructor_gives_the_details_its_reason_declares_and_the_registry_s_texts() {
    for reason in Reason::ALL {
        let refusal = made(*reason);
        let keys: Vec<&String> = refusal.details().keys().collect();
        let carried: Vec<&str> = (reason.details().iter())
            .chain(reason.also())
            .map(|(key, _)| *key)
            .filter(|key| {
                if *reason == Reason::InvalidUsage {
                    ["usage", "option"].contains(key)
                } else {
                    *reason != Reason::CopyUnfit || ["why", "holds", "reads"].contains(key)
                }
            })
            .collect();
        assert_eq!(keys, carried, "{reason:?}");
        assert_eq!(refusal.code(), reason.code());
        assert_eq!(
            (refusal.message(), refusal.fix()),
            (reason.message(), reason.fix())
        );
    }
    let bare = Refusal::port_taken();
    let declared: Vec<&str> = Reason::PortTaken
        .details()
        .iter()
        .map(|(key, _)| *key)
        .collect();
    assert_eq!(bare.details().keys().collect::<Vec<_>>(), declared);
    assert!(Refusal::data_unusable().details().is_empty());
    let keyed = Refusal::server_not_plain(&text("k"), None);
    assert_eq!(keyed.details().keys().collect::<Vec<_>>(), ["key"]);
    let other = Refusal::undeclared(&[text("agent")]);
    assert_eq!(other.details().keys().collect::<Vec<_>>(), ["nearest"]);
    let usage = [
        Refusal::invalid_usage(&text("u")),
        Refusal::invalid_usage_past_words(&text("u"), &Natural::from(64)),
        Refusal::invalid_usage_past_characters(&text("u"), &Natural::from(128)),
    ];
    let keys = usage.map(|refusal| {
        let keys = refusal.details().keys().cloned();
        keys.collect::<Vec<_>>()
    });
    assert_eq!(
        keys,
        [
            vec!["usage"],
            vec!["usage", "words"],
            vec!["usage", "characters"]
        ]
    );
    let also: Vec<&str> = Reason::InvalidUsage
        .also()
        .iter()
        .map(|(key, _)| *key)
        .collect();
    assert_eq!(also, ["option", "words", "characters"]);
    let unfit = [
        Refusal::copy_unfit_of_another_kind(),
        Refusal::copy_unfit_ahead_of_the_clock(&Natural::from(2), &Natural::from(1)),
    ];
    let keys = unfit.map(|refusal| {
        let keys = refusal.details().keys().cloned();
        keys.collect::<Vec<_>>()
    });
    assert_eq!(keys, [vec!["why"], vec!["why", "copy", "now"]]);
}

/// A reason's fix never repeats its message.
///
/// Scenario: every reason of `Reason::ALL`, with its message and its fix.
///
/// Expected behavior:
/// - neither text holds the other.
#[test]
fn a_fix_never_repeats_its_message() {
    for reason in Reason::ALL {
        let (message, fix) = (reason.message(), reason.fix());
        assert!(
            !message.contains(fix) && !fix.contains(message),
            "{reason:?} repeats its message in its fix",
        );
    }
}

/// What a refusal `data_unusable` gives as its `cause` is what the reason's entry lists, and the
/// entry lists nothing else, so that a reader who looks the reason up finds the sentence it was given.
///
/// Scenario: the refusal for each cause of `Unusable::ALL`, and the reason's causes.
///
/// Expected behavior:
/// - each refusal's details are its `cause` alone, a sentence of its own;
/// - the sentences, joined by a space in their order, are the reason's causes, whole;
/// - no two are the same.
#[test]
fn the_causes_of_data_unusable_are_those_its_refusals_give() {
    let given: Vec<String> = (Unusable::ALL.iter())
        .map(|cause| {
            let refusal = Refusal::data_unusable_for(*cause);
            assert_eq!(refusal.details().len(), 1, "{cause:?}");
            refusal.details()["cause"].as_str().unwrap().to_owned()
        })
        .collect();

    assert!(given.iter().all(|cause| cause.ends_with('.')), "{given:?}");
    assert_eq!(given.join(" "), Reason::DataUnusable.causes());
    assert_eq!(given.iter().collect::<BTreeSet<_>>().len(), given.len());
}
