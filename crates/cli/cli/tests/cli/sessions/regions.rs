// SPDX-License-Identifier: Apache-2.0
//! A runtime's registration of a prefix through the leaves: the owner's `rule` of a role whose
//! seats match by prefix and whose holds have no lease, open to any principal or to those it
//! names, a replica's start that presents the live
//! incarnation, and a read of the hold that tells it; and a start refused `superseded`, which
//! offers the replaced runtime no way back.

use client::Retry;
use munus_cli::session::STATE_DIR;
use munus_cli::{Call, Plane, SystemRandom, Unanswered, World};
use serde_json::{Value, json};
use wire::{Act, Read, Receipt, Refusal, Seen, Signal, Signalled, Until, Waited};

use super::{Failed, HOLD, Place, answered};

/// A plane that refuses every act `superseded`, as it does a take that presents an incarnation a
/// new start replaced, and answers nothing else.
struct Superseding;

impl Plane for Superseding {
    fn act(&self, _: &Call<'_>, _: &Act) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Refused {
            refusal: Box::new(Refusal::superseded()),
            kept: false,
        })
    }

    fn again(&self, _: &Call<'_>, _: &Retry) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Refused {
            refusal: Box::new(Refusal::superseded()),
            kept: false,
        })
    }

    fn signal(&self, _: &Call<'_>, _: &Signal) -> Result<Signalled, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn read(&self, _: &Call<'_>, _: &Read) -> Result<Seen, Unanswered> {
        Err(Unanswered::Unreached)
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

/// Each act the plane of `place` was given, as JSON.
fn given(place: &Place) -> Result<Vec<Value>, Failed> {
    Ok((place.plane.given().iter())
        .map(|act| serde_json::from_str(act))
        .collect::<Result<_, _>>()?)
}

/// The owner's `rule` states the role, then `eligible`, `lease`, `match` and `scope`, in the order
/// of their names, as the wire's form reads them.
///
/// Scenario: in a place, `munus rule review --data data --eligible any --lease none --match
/// prefix --scope key` (§3.1, §3.2).
///
/// Expected behavior:
/// - the plane is given one `rule`, made as `"owner"`, declaring `review`, then
///   `["eligible","any"]`, `["lease","none"]`, `["match","prefix"]` and `["scope","key"]`.
#[test]
fn a_rule_declares_a_role_matched_by_prefix_whose_holds_have_no_lease() -> Result<(), Failed> {
    let place = Place::new("prefix-rule")?;
    let words = [
        "rule",
        "review",
        "--data",
        "data",
        "--eligible",
        "any",
        "--lease",
        "none",
        "--match",
        "prefix",
        "--scope",
        "key",
    ];

    let line = answered(&place.tree(&[])?, &words)?;

    assert_eq!(line["ok"], true, "{line}");
    let acts = given(&place)?;
    assert_eq!(acts.len(), 1);
    assert_eq!(
        (&acts[0]["act"], &acts[0]["as"], &acts[0]["declared"]),
        (
            &json!("rule"),
            &json!("owner"),
            &json!([
                "review",
                ["eligible", "any"],
                ["lease", "none"],
                ["match", "prefix"],
                ["scope", "key"]
            ])
        )
    );
    Ok(())
}

/// `--eligible` is given once for each principal a role admits, and the rule states their list in
/// the line's order; `any` given alone states `any`.
///
/// Scenario: in a place, three lines of `munus rule review --data data`: with `--eligible cases`;
/// with `--eligible ana --eligible=bo`; and with `--eligible any` (§3.2).
///
/// Expected behavior:
/// - each prints its receipt;
/// - the plane is given three rules, declaring `review` then `["eligible",["cases"]]`,
///   `["eligible",["ana","bo"]]` and `["eligible","any"]`.
#[test]
fn a_rule_names_each_principal_its_role_admits_in_the_line_s_order() -> Result<(), Failed> {
    let place = Place::new("named-rule")?;
    let tree = place.tree(&[])?;
    let rule = ["rule", "review", "--data", "data"];
    let lines: [&[&str]; 3] = [
        &["--eligible", "cases"],
        &["--eligible", "ana", "--eligible=bo"],
        &["--eligible", "any"],
    ];

    let printed = (lines.iter())
        .map(|named| answered(&tree, &[&rule[..], named].concat()))
        .collect::<Result<Vec<_>, _>>()?;

    for line in &printed {
        assert_eq!(line["ok"], true, "{line}");
    }
    let declared: Vec<Value> = (given(&place)?.iter())
        .map(|act| act["declared"].clone())
        .collect();
    assert_eq!(
        declared,
        [
            json!(["review", ["eligible", ["cases"]]]),
            json!(["review", ["eligible", ["ana", "bo"]]]),
            json!(["review", ["eligible", "any"]]),
        ]
    );
    Ok(())
}

/// `any` beside a principal is refused before any act: on the wire a list is always principals,
/// and `any` is only the bare word, so the line says to state `any` alone or name principals.
///
/// Scenario: in a place, three lines of `munus rule review --data data`: with `--eligible ana
/// --eligible any`; with `--eligible any --eligible ana`, `any` first; and with `--eligible any
/// --eligible any` (§3.2).
///
/// Expected behavior:
/// - each is refused `invalid_value`, whose `option` is `--eligible`, whose `value` is `any`, and
///   whose `expected` says to state `any` alone, or name principals;
/// - the plane is given nothing.
#[test]
fn any_beside_a_principal_is_refused_before_any_act() -> Result<(), Failed> {
    let place = Place::new("any-beside")?;
    let tree = place.tree(&[])?;
    let rule = ["rule", "review", "--data", "data"];
    let lines: [&[&str]; 3] = [
        &["--eligible", "ana", "--eligible", "any"],
        &["--eligible", "any", "--eligible", "ana"],
        &["--eligible", "any", "--eligible", "any"],
    ];

    let printed = (lines.iter())
        .map(|named| answered(&tree, &[&rule[..], named].concat()))
        .collect::<Result<Vec<_>, _>>()?;

    for line in &printed {
        let details = &line["error"]["details"];
        assert_eq!(
            (
                &line["error"]["reason"],
                &details["option"],
                &details["value"]
            ),
            (&json!("invalid_value"), &json!("--eligible"), &json!("any")),
            "{line}"
        );
        let expected = details["expected"].as_str().unwrap_or_default();
        assert!(
            expected.ends_with("state `any` alone, or name principals"),
            "{line}"
        );
    }
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// `--eligible` names a principal by a text of one character at least: an empty one is refused
/// before any act, naming the option.
///
/// Scenario: in a place, three lines of `munus rule review --data data`: with `--eligible ""`;
/// with `--eligible=`; and with `--eligible ana --eligible ""` (§3.2).
///
/// Expected behavior:
/// - each is refused `invalid_value`, whose `option` is `--eligible`;
/// - the plane is given nothing.
#[test]
fn an_empty_principal_is_refused_before_any_act() -> Result<(), Failed> {
    let place = Place::new("empty-principal")?;
    let tree = place.tree(&[])?;
    let rule = ["rule", "review", "--data", "data"];
    let lines: [&[&str]; 3] = [
        &["--eligible", ""],
        &["--eligible="],
        &["--eligible", "ana", "--eligible", ""],
    ];

    let printed = (lines.iter())
        .map(|named| answered(&tree, &[&rule[..], named].concat()))
        .collect::<Result<Vec<_>, _>>()?;

    for line in &printed {
        assert_eq!(
            (
                &line["error"]["reason"],
                &line["error"]["details"]["option"]
            ),
            (&json!("invalid_value"), &json!("--eligible")),
            "{line}"
        );
    }
    assert_eq!(given(&place)?, Vec::<Value>::new());
    Ok(())
}

/// A replica's start presents the live incarnation, which it read from the registration, so that
/// it joins it; a start that presents none takes the seat anew.
///
/// Scenario: in a place whose `MUNUS_KEY` names `cases`, `munus register --data data --role
/// review`; then `munus read hold hold-1`, the plane answering it with a live registration of
/// `review/cases` and every seat under it at incarnation 1; then `munus register --data data
/// --role review --incarnation 1` (§3.3, the same principal supersedes itself).
///
/// Expected behavior:
/// - the plane is given two takes of `review/cases`, made as that seat: the first naming no
///   incarnation, the second `["incarnation","1"]`;
/// - the read prints the hold, its incarnation 1;
/// - each start's session is the principal `cases` at the seat `review/cases`.
#[test]
fn a_replica_s_start_presents_the_live_incarnation_it_read() -> Result<(), Failed> {
    let place = Place::new("prefix-replica")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("cases"))])?;
    let start = ["register", "--data", "data", "--role", "review"];

    let first = answered(&tree, &start)?;
    let read = answered(&tree, &["read", "hold", "hold-1"])?;
    let replica = answered(&tree, &[&start[..], &["--incarnation", "1"]].concat())?;

    let acts = given(&place)?;
    let declared: Vec<&Value> = acts.iter().map(|act| &act["declared"]).collect();
    assert_eq!(
        declared,
        [
            &json!(["review/cases"]),
            &json!(["review/cases", ["incarnation", "1"]])
        ]
    );
    assert!(
        acts.iter()
            .all(|act| act["act"] == "take" && act["as"] == json!({"seat": "review/cases"}))
    );
    let held: Value = serde_json::from_str(HOLD)?;
    assert_eq!(read["result"], held, "{read}");
    for line in [&first, &replica] {
        assert_eq!(
            (
                &line["result"]["register"]["principal"],
                &line["result"]["register"]["seat"]
            ),
            (&json!("cases"), &json!("review/cases")),
            "{line}"
        );
    }
    Ok(())
}

/// A start refused `superseded` offers the replaced runtime no way back: its answer gives the act
/// up, stops it and tells the person it works for, and names no next action, not even the leaf's help,
/// which says how a replica joins (§3.3).
///
/// Scenario: in a place whose `MUNUS_KEY` names `cases` and whose plane refuses every act
/// `superseded`, `munus register --data data --role review --incarnation 1`, as a runtime that a
/// new start replaced presents the incarnation it held.
///
/// Expected behavior:
/// - the line is refused `superseded`, and its fix gives the act up and tells the person;
/// - it names no next action, and no word of it names a command that registers or reads.
#[test]
fn a_start_refused_superseded_offers_no_way_back() -> Result<(), Failed> {
    let place = Place::new("prefix-superseded")?;
    let state = place.state();
    let tree = munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some("cases".into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        Superseding,
    ))?;
    let words = [
        "register",
        "--data",
        "data",
        "--role",
        "review",
        "--incarnation",
        "1",
    ];

    let line = answered(&tree, &words)?;

    assert_eq!(line["error"]["reason"], "superseded", "{line}");
    let fix = line["fix"].as_str().unwrap_or_default();
    assert!(
        fix.starts_with("Give the act up and stop: a newer start has replaced you"),
        "{line}"
    );
    assert_eq!(line["next_actions"], json!([]), "{line}");
    let said = line.to_string();
    for way_back in ["munus register", "munus read", "--incarnation"] {
        assert!(!said.contains(way_back), "{way_back}: {line}");
    }
    Ok(())
}

/// Each leaf that makes an act a runtime makes about its work says in its description that munus
/// may refuse it `superseded`, which it relays (§3.3, rule 3).
///
/// Scenario: `munus describe` of `send`, `take`, `answer`, `report`, `refuse`, `release`,
/// `cancel`, `attend`, `again` and `pull`.
///
/// Expected behavior:
/// - each lists `superseded` among its refusals.
#[test]
fn each_leaf_of_a_runtime_s_act_lists_superseded() -> Result<(), Failed> {
    let place = Place::new("lists-superseded")?;
    let tree = place.tree(&[])?;
    let leaves = [
        "send", "take", "answer", "report", "refuse", "release", "cancel", "attend", "again",
        "pull",
    ];

    for leaf in leaves {
        let line = answered(&tree, &["describe", leaf])?;
        let errors = (line["result"]["leaf"]["errors"].as_array()).ok_or("its refusals")?;
        let lists = errors.iter().any(|error| error["reason"] == "superseded");
        assert!(lists, "{leaf}: {line}");
    }
    Ok(())
}
