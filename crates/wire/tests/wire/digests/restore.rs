// SPDX-License-Identifier: Apache-2.0
//! A restore plan's digest: SHA-256 of its form under the one key `restore_plan`, against answers
//! computed apart from this crate, what the form covers, and the refusal a plan made again gives.

use std::collections::BTreeSet;

use munus_wire::{Error, Natural, Open, Reason, RestoreHead, RestorePlace, RestorePlan, Text};

/// Returns the text `word`, or why it is no text.
fn text(word: &str) -> Result<Text, Error> {
    Text::new(word)
}

/// Returns the head of `space` at `generation` and `revision`.
fn head(space: &str, generation: u64, revision: u64) -> Result<RestoreHead, Error> {
    let (generation, revision) = (Natural::from(generation), Natural::from(revision));
    Ok(RestoreHead::new(text(space)?, generation, revision))
}

/// Returns the plan that puts back at `/var/lib/munus` a copy whose bytes' SHA-256 is `0xab` 32
/// times, over a store at the era 2 whose space `dev` is at (1, 2^64 − 1) and `ops` at (3, 4).
fn undo() -> Result<RestorePlan, Error> {
    let place = RestorePlace::Directory(text("/var/lib/munus")?);
    let heads = vec![head("dev", 1, u64::MAX)?, head("ops", 3, 4)?];
    Ok(RestorePlan::new(place, [0xab; 32]).standing(Natural::from(2), heads))
}

/// A restore plan over a directory's standing store is hashed as its form under its one key, its
/// numbers as texts, and has the digest computed apart.
///
/// Scenario: the plan of `undo`, whose head holds a revision past 2^53 − 1, the last whole number a
/// JSON number holds exactly; its hashed form and its digest were computed apart from this crate.
///
/// Expected behavior:
/// - it is hashed as `{"restore_plan":{"copy":…,"place":…,"storage":"directory","store":…}}`, its
///   keys in the order of RFC 8785 and every number a text, the revision 18446744073709551615;
/// - its digest is SHA-256 of that form, as computed apart.
#[test]
fn a_restore_plan_over_a_standing_store_is_hashed_under_its_one_key_its_numbers_as_texts()
-> Result<(), Error> {
    let plan = undo()?;
    assert_eq!(
        plan.hashed()?,
        format!(
            r#"{{"restore_plan":{{"copy":{{"sha256":"{}"}},"place":"/var/lib/munus","storage":"directory","store":{{"era":"2","heads":[{{"generation":"1","revision":"18446744073709551615","space":"dev"}},{{"generation":"3","revision":"4","space":"ops"}}],"stands":true}}}}}}"#,
            "ab".repeat(32)
        )
    );
    assert_eq!(
        plan.digest()?.as_str(),
        "sha256:e383ce865dc6c2b4e3d9196207a435663992ef600bf52c028ca3cb39392145c1"
    );
    Ok(())
}

/// A restore plan on Postgres names its database by host, port, name and schema, with the anchor's
/// directory, and where no store stands says that alone.
///
/// Scenario: the plan that puts back a copy whose bytes' SHA-256 is 32 zero bytes in the schema
/// `munus` of the database `munus` at `db.example`, port 5432, its anchor kept in
/// `/var/lib/munus`, where no store stands; its hashed form and its digest were computed apart.
///
/// Expected behavior:
/// - its place is the object of `data`, `database`, `host`, `port` and `schema`, and nothing else;
/// - its store is `{"stands":false}`;
/// - its digest is SHA-256 of that form, as computed apart.
#[test]
fn a_restore_plan_on_postgres_names_its_database_and_where_no_store_stands_says_so()
-> Result<(), Error> {
    let place = RestorePlace::Postgres {
        host: text("db.example")?,
        port: Natural::from(5432),
        database: text("munus")?,
        schema: text("munus")?,
        data: text("/var/lib/munus")?,
    };
    let plan = RestorePlan::new(place, [0; 32]);
    assert_eq!(
        plan.hashed()?,
        format!(
            r#"{{"restore_plan":{{"copy":{{"sha256":"{}"}},"place":{{"data":"/var/lib/munus","database":"munus","host":"db.example","port":"5432","schema":"munus"}},"storage":"postgres","store":{{"stands":false}}}}}}"#,
            "0".repeat(64)
        )
    );
    assert_eq!(
        plan.digest()?.as_str(),
        "sha256:dfac76a60bcde29d97391445c9829e4d147fa205b760b0ba40d8d2f67a5425bf"
    );
    Ok(())
}

/// Each part of a restore plan moves its digest, so that an apply restores only what its plan
/// read.
///
/// Scenario: the plan of `undo`, and that plan with one thing other each: its place, its copy's
/// SHA-256, no store standing, the store's era, a head's generation, a head's revision, and a
/// space more.
///
/// Expected behavior:
/// - the eight plans have eight digests.
#[test]
fn each_part_of_a_restore_plan_moves_its_digest() -> Result<(), Error> {
    let at = |path: &str| text(path).map(RestorePlace::Directory);
    let heads = || -> Result<Vec<RestoreHead>, Error> {
        Ok(vec![head("dev", 1, u64::MAX)?, head("ops", 3, 4)?])
    };
    let two = Natural::from(2);
    let plans = [
        undo()?,
        RestorePlan::new(at("/var/lib/other")?, [0xab; 32]).standing(two.clone(), heads()?),
        RestorePlan::new(at("/var/lib/munus")?, [0xac; 32]).standing(two.clone(), heads()?),
        RestorePlan::new(at("/var/lib/munus")?, [0xab; 32]),
        RestorePlan::new(at("/var/lib/munus")?, [0xab; 32]).standing(Natural::from(3), heads()?),
        RestorePlan::new(at("/var/lib/munus")?, [0xab; 32]).standing(
            two.clone(),
            vec![head("dev", 2, u64::MAX)?, head("ops", 3, 4)?],
        ),
        RestorePlan::new(at("/var/lib/munus")?, [0xab; 32]).standing(
            two.clone(),
            vec![head("dev", 1, u64::MAX)?, head("ops", 3, 5)?],
        ),
        RestorePlan::new(at("/var/lib/munus")?, [0xab; 32])
            .standing(two, [heads()?, vec![head("qa", 1, 1)?]].concat()),
    ];
    let digests: BTreeSet<String> = (plans.iter())
        .map(|plan| plan.digest().map(|digest| digest.as_str().to_owned()))
        .collect::<Result<_, _>>()?;
    assert_eq!(digests.len(), plans.len());
    Ok(())
}

/// A restore plan holds its heads in the order of their spaces, so that two reads of one store
/// that list its spaces in two orders make one plan.
///
/// Scenario: the plan of `undo`, and the same plan given its heads with `ops` first.
///
/// Expected behavior:
/// - the two have one hashed form.
#[test]
fn a_restore_plan_holds_its_heads_in_the_order_of_their_spaces() -> Result<(), Error> {
    let place = RestorePlace::Directory(text("/var/lib/munus")?);
    let heads = vec![head("ops", 3, 4)?, head("dev", 1, u64::MAX)?];
    let turned = RestorePlan::new(place, [0xab; 32]).standing(Natural::from(2), heads);
    assert_eq!(turned.hashed()?, undo()?.hashed()?);
    Ok(())
}

/// A plan made again that is another refuses the apply as `restore_moved`, with the digest the
/// apply named, its own digest and its own store.
///
/// Scenario: the plan of `undo`, over a standing store, made again where the apply named the
/// digest of the same plan over no store.
///
/// Expected behavior:
/// - the refusal is `restore_moved`;
/// - its `planned` is the digest the apply named, and its `now` the plan's own digest;
/// - its `store` stands at the era 2, its first head `dev`'s, at the generation 1 and the
///   revision 18446744073709551615.
#[test]
fn a_plan_made_again_that_is_another_refuses_the_apply_with_its_own_digest_and_store()
-> Result<(), Error> {
    let now = undo()?;
    let place = RestorePlace::Directory(text("/var/lib/munus")?);
    let planned = RestorePlan::new(place, [0xab; 32]).digest()?;

    let refusal = now.moved(&planned)?;

    let details = refusal.details();
    assert_eq!(refusal.reason(), &Open::Known(Reason::RestoreMoved));
    assert_eq!(
        (&details["planned"], &details["now"]),
        (&planned.as_str().into(), &now.digest()?.as_str().into())
    );
    let (store, head) = (&details["store"], &details["store"]["heads"][0]);
    assert_eq!(
        (&store["stands"], &store["era"]),
        (&true.into(), &"2".into())
    );
    assert_eq!(
        (&head["space"], &head["generation"], &head["revision"]),
        (&"dev".into(), &"1".into(), &"18446744073709551615".into())
    );
    Ok(())
}
