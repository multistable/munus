// SPDX-License-Identifier: Apache-2.0
//! A plan's digest: SHA-256 of its form under the one key `plan`, against the known answers of
//! `fixtures/digests.json`, and what the form covers (§5; §9, clause 3).

use munus_wire::{Content, Digest, Error, MadeAs, Natural, Plan, Selection, Text};
use serde::Deserialize;
use serde_json::json;

/// The known answers' plans.
#[derive(Deserialize)]
struct Answers {
    plans: Vec<PlanAnswer>,
}

/// A plan's form, its hashed form and its digest.
#[derive(Deserialize)]
struct PlanAnswer {
    plan: Plan,
    hashed: String,
    digest: String,
}

/// Returns the known answers' plans, or why they are not read.
fn answers() -> Result<Vec<PlanAnswer>, serde_json::Error> {
    serde_json::from_str::<Answers>(super::DIGESTS).map(|answers| answers.plans)
}

/// Returns the text `word`, or why it is no text.
fn text(word: &str) -> Result<Text, Error> {
    Text::new(word)
}

/// Returns the plan made as `agent/ana` to `agent/bo` and `agent/cy`, of the content `"Pause."`,
/// against the first epoch, stating its conversation's name and a deadline.
fn stating_two() -> Result<Plan, Error> {
    let content = Content::new(json!("Pause.")).digest()?;
    let to = vec![text("agent/bo")?, text("agent/cy")?];
    let stated = vec![
        (text("context")?, text("pause")?),
        (text("deadline")?, text("1209600")?),
    ];
    Ok(Plan::new(
        MadeAs::Seat(text("agent/ana")?),
        to,
        content,
        Natural::from(1),
    )
    .stated(stated))
}

/// Every plan of the known answers has the hashed form and the digest stated: SHA-256 of its form
/// under the one key `plan`, its keys in the order of RFC 8785.
///
/// Scenario: four plans, computed apart from this crate: one to three seats stating a name for its
/// conversation and a deadline, the same with its seats in another order, the same stating
/// nothing else, and one to a seat whose point holds a letter past ASCII, stating what it is about
/// (§5).
///
/// Expected behavior:
/// - each is hashed as `{"plan":{"as":…,"content":…,"epoch":…,"stated":…,"to":…}}`, and its
///   digest is the one stated;
/// - the four have four digests: the same seats in another order are another plan, and so is the
///   same send stating nothing else.
#[test]
fn every_plan_of_the_known_answers_has_the_hashed_form_and_the_digest_stated() {
    let answers = answers().unwrap();
    let digests: Vec<String> = answers
        .iter()
        .map(|answer| {
            assert_eq!(answer.plan.hashed().unwrap(), answer.hashed);
            let digest = answer.plan.digest().unwrap();
            assert_eq!(digest.as_str(), answer.digest);
            digest.as_str().to_owned()
        })
        .collect();

    assert_eq!(answers.len(), 4);
    assert!(
        answers
            .iter()
            .all(|answer| answer.hashed.starts_with(r#"{"plan":{"as":"#))
    );
    let mut distinct = digests.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), 4);
}

/// A plan's digest covers each part of its form: any one of them stated otherwise is another plan,
/// and the same form made again the same one.
///
/// Scenario: a plan to two seats stating a name and a deadline, made twice; then that plan with,
/// each alone, another seat made as, its seats in the other order, one seat fewer, another
/// content, another epoch, another name, no deadline, and nothing else stated (§5: "two plans
/// that differ only in what else they state are two plans").
///
/// Expected behavior:
/// - the plan made twice has one digest;
/// - each of the eight changes has a digest of its own, none of them the first plan's.
#[test]
fn a_plan_s_digest_covers_each_part_of_its_form() {
    let plan = stating_two().unwrap();
    let again = stating_two().unwrap();
    let mut changed = Vec::new();
    for change in 0..8 {
        let mut other = stating_two().unwrap();
        match change {
            0 => other.made_as = MadeAs::Seat(text("agent/dee").unwrap()),
            1 => other.to.reverse(),
            2 => drop(other.to.pop()),
            3 => other.content = Content::new(json!("Go on.")).digest().unwrap(),
            4 => other.epoch = Natural::from(2),
            5 => other.stated[0].1 = text("another").unwrap(),
            6 => drop(other.stated.pop()),
            _ => other.stated.clear(),
        }
        changed.push(other.digest().unwrap());
    }

    assert_eq!(plan.digest().unwrap(), again.digest().unwrap());
    let mut all: Vec<Digest<Plan>> = changed.clone();
    all.push(plan.digest().unwrap());
    all.sort_by(|one, other| one.as_str().cmp(other.as_str()));
    all.dedup();
    assert_eq!((changed.len(), all.len()), (8, 9));
}

/// No act, content or selection has a plan's digest: each is hashed under its own key.
///
/// Scenario: a plan, and a content holding its very form; and a plan to two seats beside the
/// selection of the same two seats in their order (§5; §9, clause 3).
///
/// Expected behavior:
/// - the content's digest is not the plan's, and the selection's is not the plan's;
/// - the plan's hashed form is its form under `plan`, the content's that same form under `content`.
#[test]
fn no_content_or_selection_has_a_plan_s_digest() {
    let plan = stating_two().unwrap();
    let form = serde_json::to_value(&plan).unwrap();
    let content = Content::new(form.clone());
    let selection = Selection::new(plan.to.clone());

    assert_ne!(
        content.digest().unwrap().as_str(),
        plan.digest().unwrap().as_str()
    );
    assert_ne!(
        selection.digest().unwrap().as_str(),
        plan.digest().unwrap().as_str()
    );
    let hashed: serde_json::Value = serde_json::from_str(&plan.hashed().unwrap()).unwrap();
    assert_eq!(hashed, json!({ "plan": form }));
    let contained: serde_json::Value = serde_json::from_str(&content.hashed().unwrap()).unwrap();
    assert_eq!(contained, json!({ "content": form }));
}
