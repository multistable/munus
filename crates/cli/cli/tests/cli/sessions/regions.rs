// SPDX-License-Identifier: Apache-2.0
//! A runtime's registration of a prefix through the leaves: the owner's `rule` of a role whose
//! seats match by prefix and whose holds have no lease, a replica's start that presents the live
//! incarnation, and a read of the hold that tells it.

use serde_json::{Value, json};

use super::{Failed, HOLD, Place, answered};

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
