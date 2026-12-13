// SPDX-License-Identifier: Apache-2.0
//! A runtime's registration of a prefix through the leaves: the owner's `rule` of a role whose
//! seats match by prefix and whose holds have no lease, a replica's start that presents the live
//! incarnation, and a read of the hold that tells it; and a start refused `superseded`, which
//! offers the replaced runtime no way back.

use client::Retry;
use munus_cli::session::STATE_DIR;
use munus_cli::{Call, Plane, SystemRandom, Unanswered, World};
use serde_json::{Value, json};
use wire::{Act, Read, Receipt, Refusal, Seen, Signal, Signalled, Waited};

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

    fn wait(&self, _: &Call<'_>, _: &Read, _: u16) -> Result<Waited, Unanswered> {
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
/// Scenario: in a place, `munus rule prebind --data data --eligible any --lease none --match
/// prefix --scope key` (§3.1, §3.2).
///
/// Expected behavior:
/// - the plane is given one `rule`, made as `"owner"`, declaring `prebind`, then
///   `["eligible","any"]`, `["lease","none"]`, `["match","prefix"]` and `["scope","key"]`.
#[test]
fn a_rule_declares_a_role_matched_by_prefix_whose_holds_have_no_lease() -> Result<(), Failed> {
    let place = Place::new("prefix-rule")?;
    let words = [
        "rule",
        "prebind",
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
                "prebind",
                ["eligible", "any"],
                ["lease", "none"],
                ["match", "prefix"],
                ["scope", "key"]
            ])
        )
    );
    Ok(())
}

/// A replica's start presents the live incarnation, which it read from the registration, so that
/// it joins it; a start that presents none takes the seat anew.
///
/// Scenario: in a place whose `MUNUS_KEY` names `deals`, `munus register --data data --role
/// prebind`; then `munus read hold hold-1`, the plane answering it with a live registration of
/// `prebind/deals` and every seat under it at incarnation 1; then `munus register --data data
/// --role prebind --incarnation 1` (§3.3, the same principal supersedes itself).
///
/// Expected behavior:
/// - the plane is given two takes of `prebind/deals`, made as that seat: the first naming no
///   incarnation, the second `["incarnation","1"]`;
/// - the read prints the hold, its incarnation 1;
/// - each start's session is the principal `deals` at the seat `prebind/deals`.
#[test]
fn a_replica_s_start_presents_the_live_incarnation_it_read() -> Result<(), Failed> {
    let place = Place::new("prefix-replica")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("deals"))])?;
    let start = ["register", "--data", "data", "--role", "prebind"];

    let first = answered(&tree, &start)?;
    let read = answered(&tree, &["read", "hold", "hold-1"])?;
    let replica = answered(&tree, &[&start[..], &["--incarnation", "1"]].concat())?;

    let acts = given(&place)?;
    let declared: Vec<&Value> = acts.iter().map(|act| &act["declared"]).collect();
    assert_eq!(
        declared,
        [
            &json!(["prebind/deals"]),
            &json!(["prebind/deals", ["incarnation", "1"]])
        ]
    );
    assert!(
        acts.iter()
            .all(|act| act["act"] == "take" && act["as"] == json!({"seat": "prebind/deals"}))
    );
    let held: Value = serde_json::from_str(HOLD)?;
    assert_eq!(read["result"], held, "{read}");
    for line in [&first, &replica] {
        assert_eq!(
            (
                &line["result"]["register"]["principal"],
                &line["result"]["register"]["seat"]
            ),
            (&json!("deals"), &json!("prebind/deals")),
            "{line}"
        );
    }
    Ok(())
}

/// A start refused `superseded` offers the replaced runtime no way back: its answer gives the act
/// up and tells the person who runs munus, and names no next action, not even the leaf's help,
/// which says how a replica joins (§3.3).
///
/// Scenario: in a place whose `MUNUS_KEY` names `deals` and whose plane refuses every act
/// `superseded`, `munus register --data data --role prebind --incarnation 1`, as a runtime that a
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
            "MUNUS_KEY" => Some("deals".into()),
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
        "prebind",
        "--incarnation",
        "1",
    ];

    let line = answered(&tree, &words)?;

    assert_eq!(line["error"]["reason"], "superseded", "{line}");
    let fix = line["fix"].as_str().unwrap_or_default();
    assert!(
        fix.starts_with("Give the act up, and tell the person who runs munus"),
        "{line}"
    );
    assert_eq!(line["next_actions"], json!([]), "{line}");
    let said = line.to_string();
    for way_back in ["munus register", "munus read", "--incarnation"] {
        assert!(!said.contains(way_back), "{way_back}: {line}");
    }
    Ok(())
}
