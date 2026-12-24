// SPDX-License-Identifier: Apache-2.0
//! The leaf `restore`, over a composition of the test's own that plans a store as it stands and
//! applies only where the command's check passes ([`Restores`]): the plan's digest and the apply
//! line it offers; an apply that names that digest restores, and one that names another is
//! refused `restore_moved`; its usage; and a store on Postgres, which this version does not
//! restore. The program's tests restore a real store.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use munus_cli::serve::{
    Asked, Backed, Backing, Head, Lost, Migrated, Migrating, Planned, Postgres, PutBack, Restore,
    Restored, Restoring, Standing, Stored,
};
use munus_cli::{Error, Settings, SystemClock, tree_in};
use serde_json::{Value, json};

use crate::census::{census_of, runs_of};
use crate::planted::Failed;
use crate::sessions::{Place, census_tree};

/// A composition whose store stands at the era 2, its head `dev` at generation 3 and revision 9,
/// and whose copy's head there is at revision 7: its plan says so, and its apply restores only
/// where the command's check passes, counting each it did and each it was asked.
struct Restores {
    /// How many restores it was asked for, a plan or an apply.
    asked: AtomicUsize,
    /// How many applies it did.
    applied: AtomicUsize,
}

impl Restores {
    /// Returns a composition asked nothing yet.
    const fn new() -> Self {
        Self {
            asked: AtomicUsize::new(0),
            applied: AtomicUsize::new(0),
        }
    }
}

/// Returns the head of `dev` at generation 3 and `revision`.
fn head(revision: u64) -> Head {
    Head {
        space: "dev".to_owned(),
        generation: 3,
        revision,
    }
}

impl Restoring for Restores {
    fn restore(&self, _: &Path, _: &Path, _: &[u8], asked: Restore<'_>) -> Result<Restored, Error> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let planned = Planned {
            store: Some(Standing {
                era: 2,
                heads: vec![head(9)],
            }),
            copy: vec![head(7)],
            lost: vec![Lost {
                space: "dev".to_owned(),
                entries: 2,
            }],
            anchored: true,
            raises: Vec::new(),
            begins: 3,
        };
        Ok(match asked {
            Restore::Plan => Restored::Planned(planned),
            Restore::Apply(check) if !check(&planned) => Restored::Moved(planned),
            Restore::Apply(_) => {
                self.applied.fetch_add(1, Ordering::SeqCst);
                Restored::Applied(PutBack {
                    store: Standing {
                        era: 3,
                        heads: vec![head(7)],
                    },
                    made: false,
                    raised: Vec::new(),
                })
            }
        })
    }
}

impl Backing for Restores {
    fn backup(&self, _: Stored<'_>, _: &mut (dyn std::io::Write + Send)) -> Result<Backed, Error> {
        Err(Error::Uncopied(None))
    }
}

impl Migrating for Restores {
    fn migrate(&self, _: &Postgres, _: Asked) -> Result<Migrated, Error> {
        Err(Error::Unmigrated)
    }
}

/// Returns the output of `munus <line>` in `place`'s world over `composition`, as JSON.
fn answered(place: &Place, composition: &'static Restores, line: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
    let tree = tree_in(place.world(&[]).serving(composition))?;
    let answered = munus_cli::answer(&tree, &words, &Settings::default(), &SystemClock)?;
    Ok(serde_json::to_value(answered.output())?)
}

/// Returns each command `said` offers next.
fn offered(said: &Value) -> Vec<String> {
    (said["next_actions"].as_array().into_iter().flatten())
        .filter_map(|next| next["command"].as_str().map(str::to_owned))
        .collect()
}

/// The census runs every line of `restore` and finds nothing.
///
/// Scenario: the census of the leaf `restore` of the program's tree alone, in the census's world,
/// whose composition plans and applies whatever digest it is named: its two examples within their
/// limit and past it, under a value of `MUNUS_OUTPUT` that is not understood, its help, the five
/// lines it states will refuse and the reader's own refusals made from its declaration.
///
/// Expected behavior:
/// - the census ran at least ten lines of `restore`;
/// - it finds nothing of `restore`.
#[test]
fn the_census_runs_every_line_of_restore_and_finds_nothing() -> Result<(), Failed> {
    let restore = |path: &str| path == "restore";
    let ran = runs_of(&census_tree()?, restore).len();
    let found = census_of(&census_tree()?, restore);
    assert!(ran >= 10, "{ran}");
    assert_eq!(found, Vec::new());
    Ok(())
}

/// A plan gives its digest and offers its own line with `--apply` and that digest; the apply that
/// names it restores, and is never refused `restore_moved`; one that names another digest is
/// refused `restore_moved`, naming both and the store as it stands, and restores nothing.
///
/// Scenario: a place whose data directory holds a token, and a copy at `kept.copy`; over a
/// composition whose store stands at the era 2: `munus restore --data data --from kept.copy
/// --plan`; then the apply line it offers, run as it is written; then the same line naming the
/// digest of 64 zeros.
///
/// Expected behavior:
/// - the plan's `store` is the digest's form of the store, with its era and head as texts, its
///   copy's head in the same form, its `begins` 3 and its `digest` a digest, and it says to stop
///   every server on the store before the apply;
/// - it offers `munus backup --help`, then its own line with `--plan` replaced by `--apply` and
///   the digest, then `munus restore --help`;
/// - the apply restores: its result is no plan, the store at the era 3, and the composition did one
///   apply;
/// - the other is refused `restore_moved`, its `planned` the zeros, its `now` the plan's digest and
///   its `store` the plan's; the composition did no second apply.
#[test]
fn an_apply_restores_where_it_names_its_plan_s_digest_and_is_moved_where_it_names_another()
-> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-applied")?;
    std::fs::write(place.root().join("kept.copy"), b"a copy\n")?;
    let line = ["restore", "--data", "data", "--from", "kept.copy"];

    let mut planning = line.to_vec();
    planning.push("--plan");
    let plan = answered(&place, &RESTORES, &planning)?;
    let digest = plan["result"]["restore"]["digest"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let apply = format!("munus restore --data data --from kept.copy --apply {digest}");
    let mut applying = line.to_vec();
    applying.extend(["--apply", &digest]);
    let applied = answered(&place, &RESTORES, &applying)?;
    let counted = RESTORES.applied.load(Ordering::SeqCst);
    let zeros = format!("sha256:{}", "0".repeat(64));
    let mut other = line.to_vec();
    other.extend(["--apply", &zeros]);
    let moved = answered(&place, &RESTORES, &other)?;

    assert_eq!(
        plan["result"]["restore"]["store"],
        json!({ "stands": true, "era": "2", "heads": [{ "space": "dev", "generation": "3", "revision": "9" }] }),
        "{plan}"
    );
    assert_eq!(
        plan["result"]["restore"]["copy"]["heads"],
        json!([{ "space": "dev", "generation": "3", "revision": "7" }]),
        "{plan}"
    );
    assert_eq!(plan["result"]["restore"]["begins"], 3);
    assert_eq!(
        plan["result"]["restore"]["before_apply"],
        "Stop every server on this store before --apply: one left running does not serve what the restore puts back, and an act it takes after the plan may be lost."
    );
    assert!(
        digest.starts_with("sha256:") && digest.len() == 71,
        "{digest}"
    );
    assert_eq!(
        offered(&plan),
        [
            "munus backup --help",
            apply.as_str(),
            "munus restore --help"
        ]
    );
    assert_eq!(
        (
            &applied["result"]["restore"]["plan"],
            &applied["result"]["restore"]["store"]["era"]
        ),
        (&json!(false), &json!("3")),
        "{applied}"
    );
    assert_eq!(counted, 1);
    assert_eq!(moved["error"]["reason"], "restore_moved", "{moved}");
    let details = &moved["error"]["details"];
    assert_eq!(
        (&details["planned"], &details["now"], &details["store"]),
        (
            &json!(zeros),
            &json!(digest),
            &plan["result"]["restore"]["store"]
        )
    );
    assert_eq!(RESTORES.applied.load(Ordering::SeqCst), 1);
    Ok(())
}

/// A bare `restore` is refused `missing_option` naming `--from`; `--from` with neither `--plan`
/// nor `--apply`, or with both, `invalid_usage` with the leaf's template, offering its help; and a
/// word of the line past 128 characters leaves the apply line out of the plan, which still gives
/// its digest.
///
/// Scenario: a place, over a composition that plans: `munus restore`; `munus restore --data data
/// --from kept.copy`; the same with `--plan` and `--apply` and a digest; and `munus restore
/// --data data --from <path> --plan`, the path 140 characters long, naming a copy there.
///
/// Expected behavior:
/// - `missing_option` naming `--from`;
/// - `invalid_usage` twice, its usage the template, offering `munus restore --help`;
/// - the plan of the long path gives its digest and offers no line with `--apply`; the composition
///   was asked once, for it.
#[test]
fn restore_s_usage_is_refused_and_a_long_word_leaves_the_apply_line_out() -> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-usage")?;
    let long = format!("{}.copy", "k".repeat(135));
    std::fs::write(place.root().join(&long), b"a copy\n")?;
    let digest = format!("sha256:{}", "0".repeat(64));

    let bare = answered(&place, &RESTORES, &["restore"])?;
    let neither = answered(
        &place,
        &RESTORES,
        &["restore", "--data", "data", "--from", "kept.copy"],
    )?;
    let both = answered(
        &place,
        &RESTORES,
        &[
            "restore",
            "--data",
            "data",
            "--from",
            "kept.copy",
            "--plan",
            "--apply",
            &digest,
        ],
    )?;
    let planned = answered(
        &place,
        &RESTORES,
        &["restore", "--data", "data", "--from", &long, "--plan"],
    )?;

    assert_eq!(
        (
            &bare["error"]["reason"],
            &bare["error"]["details"]["option"]
        ),
        (&json!("missing_option"), &json!("--from")),
        "{bare}"
    );
    let template = "munus restore --from <from> [--config <config>] [--mode <mode>] [--data <data>] [--plan] [--apply <apply>]";
    for said in [&neither, &both] {
        assert_eq!(
            (&said["error"]["reason"], &said["error"]["details"]["usage"]),
            (&json!("invalid_usage"), &json!(template)),
            "{said}"
        );
        assert_eq!(offered(said), ["munus restore --help"]);
    }
    assert!(
        planned["result"]["restore"]["digest"].is_string(),
        "{planned}"
    );
    assert!(
        offered(&planned)
            .iter()
            .all(|line| !line.contains("--apply")),
        "{planned}"
    );
    assert_eq!(RESTORES.asked.load(Ordering::SeqCst), 1);
    Ok(())
}

/// A restore of a store on Postgres is refused `not_built` before it reads the copy or the store:
/// this version restores a data directory's store alone.
///
/// Scenario: a place whose `munus.toml` names a store on Postgres in development, its data
/// directory in the place; `munus restore --config munus.toml --from missing.copy --plan`, no file
/// at `missing.copy`.
///
/// Expected behavior:
/// - `not_built`, its `stop` naming a restore of a store on Postgres;
/// - the composition was asked nothing.
#[test]
fn a_restore_of_a_store_on_postgres_is_not_built_before_anything_is_read() -> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-postgres")?;
    let data = place.root().join("kept");
    std::fs::write(
        place.root().join("munus.toml"),
        format!(
            "[store]\nkind = \"postgres\"\ndata = \"{}\"\nurl = \"postgresql://munus@db.example:5432/munus\"\n",
            data.display()
        ),
    )?;

    let said = answered(
        &place,
        &RESTORES,
        &[
            "restore",
            "--config",
            "munus.toml",
            "--from",
            "missing.copy",
            "--plan",
        ],
    )?;

    assert_eq!(
        (&said["error"]["reason"], &said["error"]["details"]["stop"]),
        (
            &json!("not_built"),
            &json!("a restore of a store on Postgres")
        ),
        "{said}"
    );
    assert_eq!(RESTORES.asked.load(Ordering::SeqCst), 0);
    Ok(())
}

/// A `--from` that names no regular file once its links are followed is refused `invalid_value`
/// before a byte of it is read: a directory, a link to one, and a device.
///
/// Scenario: a place whose data directory holds a token, a directory `kept`, and a link
/// `kept.link` to it; `munus restore --data data --from <from> --plan` with each of `kept`,
/// `kept.link` and `/dev/null`.
///
/// Expected behavior:
/// - each is refused `invalid_value`, naming `--from` and the value given;
/// - the composition was asked nothing.
#[cfg(unix)]
#[test]
fn a_from_that_names_no_regular_file_is_refused_invalid_value_before_it_is_read()
-> Result<(), Failed> {
    static RESTORES: Restores = Restores::new();
    let place = Place::new("restore-irregular")?;
    std::fs::create_dir(place.root().join("kept"))?;
    std::os::unix::fs::symlink(place.root().join("kept"), place.root().join("kept.link"))?;

    let mut refused = Vec::new();
    for from in ["kept", "kept.link", "/dev/null"] {
        let line = ["restore", "--data", "data", "--from", from, "--plan"];
        let said = answered(&place, &RESTORES, &line)?;
        let details = &said["error"]["details"];
        refused.push((
            said["error"]["reason"].clone(),
            details["option"].clone(),
            details["value"].clone(),
        ));
    }

    let wanted = |from: &str| (json!("invalid_value"), json!("--from"), json!(from));
    assert_eq!(
        refused,
        vec![wanted("kept"), wanted("kept.link"), wanted("/dev/null")]
    );
    assert_eq!(RESTORES.asked.load(Ordering::SeqCst), 0);
    Ok(())
}
