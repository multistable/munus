// SPDX-License-Identifier: Apache-2.0
//! A plan, each act and read in the wire's words (§5): its answer names the gated act it waits as,
//! with its plan's digest, count, selection, epoch and expiry, and no outcome, and it opens
//! nothing; a read of the gated act shows its author the form its digest is made of, which hashes
//! to that digest, and what it says, read by its author's key; another seat reads it as no such
//! act, as the kernel answers it, and a read made as the owner stops as not built; it expires when
//! it says, else at its deadline, else a day
//! after it is made; and one whose expiry is already past when it is made is made, waiting, and
//! ends expired at the courier's next pass, its author's head told `ending`. A content the kernel
//! holds as its own text, as an act made in its words gives, is shown as the wire's digest of it.

use kernel::acts::Stated;
use kernel::shape::machine::Referred;
use kernel::shape::turn::Item;
use munus_machine::{Acted, Admission, Failed};
use serde_json::Value;
use wire::{
    Act, Content, Fact, FactKind, GatedSeen, GatedState, MadeAs, Natural, Open, Plan, PlanSeen,
    Read, Receipt, Seen, Selection,
};

use super::selected::{acted, text, world};
use super::{head, to_ana};
use crate::space::{agent, answered, made, principal, send};

/// The receipt of what an act came to; a failure names what it came to.
pub(super) fn receipt(came: Result<Acted, Failed>) -> Receipt {
    match came {
        Ok(Acted::Receipt(receipt)) => receipt,
        other => panic!("the act was answered no receipt: {other:?}"),
    }
}

/// What `by` sees of the gated act `id`, read as its seat `agent/<by>`, or as `"owner"` where `by`
/// is the owner, through the wire.
pub(super) fn gated(
    world: &crate::space::World,
    by: &str,
    id: &str,
) -> Result<Option<Seen>, Failed> {
    let made_as = if by == "owner" {
        r#""owner""#.to_owned()
    } else {
        format!(r#"{{"seat":"agent/{by}"}}"#)
    };
    let line = format!(r#"{{"as":{made_as},"of":{{"gated":"{id}"}}}}"#);
    let read: Read = serde_json::from_str(&line).unwrap();
    answered(world.machine.viewed(&text(by), &read))
}

/// `who`'s plan under the id `id` of `content` to the seats `agent/<point>` of `to`, in their
/// order, with the pairs `more` before `plan`, in the list form.
pub(super) fn plan(id: &str, who: &str, to: &[&str], more: &str, content: &str) -> String {
    let seats: Vec<String> = to
        .iter()
        .map(|point| format!(r#""agent/{point}""#))
        .collect();
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/{who}"}},"declared":[[{}]{more},["plan",true]],"content":"{content}"}}"#,
        seats.join(",")
    )
}

/// The form of `who`'s plan the line `line` carries to the seats `agent/<point>` of `to`, made
/// against the first epoch, stating `stated`, as the test writes it from the wire's words alone.
fn form_of(line: &str, who: &str, to: &[&str], stated: &[(&str, &str)]) -> Plan {
    let act: Act = serde_json::from_str(line).unwrap();
    let content = act.content.unwrap().digest().unwrap();
    let seats = to
        .iter()
        .map(|point| text(&format!("agent/{point}")))
        .collect();
    let pairs = (stated.iter()).map(|(name, value)| (text(name), text(value)));
    Plan::new(
        MadeAs::Seat(text(&format!("agent/{who}"))),
        seats,
        content,
        Natural::from(1),
    )
    .stated(pairs.collect())
}

/// What a read or an answer says of the plan of `form`: its digest, its count and its selection's
/// digest, from the form, against the first epoch.
fn plan_seen(form: &Plan) -> PlanSeen {
    let count = u64::try_from(form.to.len()).unwrap();
    let selection = Selection::new(form.to.clone()).digest().unwrap();
    PlanSeen::new(
        form.digest().unwrap(),
        Natural::from(count),
        selection,
        Natural::from(1),
    )
}

/// The state of what a read of a gated act sees, and when it expires.
fn state(seen: &Result<Option<Seen>, Failed>) -> (Open<GatedState>, Natural) {
    match seen {
        Ok(Some(Seen::Gated(gated))) => (gated.state.clone(), gated.expires.clone()),
        other => panic!("the read saw no gated act: {other:?}"),
    }
}

/// The line of a pause notice planned by ana to cy, bo and dee, in that order, in a conversation of
/// her own, expiring at 90000.
pub(super) const PAUSE: &str = r#"{"id":"p1","act":"send","as":{"seat":"agent/ana"},"declared":[["agent/cy","agent/bo","agent/dee"],["context","pause-notice"],["expires","90000"],["plan",true]],"content":"New work pauses until Monday."}"#;

/// A plan is answered with the gated act it waits as and its plan, with no outcome, and opens
/// nothing; a read of that act shows its author the form its digest is made of and what it says.
///
/// Scenario: a space where ana and bo are registered; ana plans `New work pauses until Monday.` to
/// `agent/cy`, `agent/bo` and `agent/dee`, in that order, in the conversation `pause-notice`,
/// expiring at 90000; then reads the gated act its answer names; bo reads `task-1` (§5; §13, the
/// reads `{receipt}` and `{gated}`).
///
/// Expected behavior:
/// - the answer names `gated-act-1`, a gated act, with no outcome, and its plan: the digest of the
///   form the test writes from the wire's words alone, 3 tasks, the selection's digest of the
///   three seats in their order, the epoch 1 and the expiry 90000;
/// - ana's read shows `gated-act-1` waiting for `apply`, expiring at 90000, with the same plan and
///   its form, whose digest it is, and what it says; the epoch is 1 in the answer, the read and
///   the form;
/// - bo sees no `task-1`: the plan opened nothing.
#[test]
fn a_plan_is_answered_with_its_gated_act_and_its_plan_and_shows_its_author_its_form() {
    let world = world("planned-answer", 10, &["ana", "bo"]);
    let to = ["cy", "bo", "dee"];
    let form = form_of(PAUSE, "ana", &to, &[("context", "pause-notice")]);

    let answer = receipt(acted(&world, "ana", PAUSE));
    let read = gated(&world, "ana", "gated-act-1");
    let task = super::selected::seen(&world, "bo", r#"{"task":"task-1"}"#);

    let mut answered_plan = plan_seen(&form);
    answered_plan.expires = Some(Natural::from(90_000));
    assert_eq!(answer.outcome, None);
    let opened = vec![Fact::new(FactKind::GatedAct, text("gated-act-1"))];
    assert_eq!(answer.opened, opened);
    assert_eq!(answer.plan.as_deref(), Some(&answered_plan));
    let mut read_plan = plan_seen(&form);
    read_plan.form = Some(form.clone());
    let content = serde_json::from_str::<Act>(PAUSE).unwrap().content;
    let mut expected = GatedSeen::new(
        Open::Known(GatedState::Waiting),
        text("apply"),
        Natural::from(90_000),
    );
    expected.plan = Some(Box::new(read_plan));
    expected.text = content;
    assert_eq!(read, Ok(Some(Seen::Gated(expected))));
    assert_eq!(form.digest().unwrap(), answered_plan.digest);
    assert_eq!(task, None);
}

/// A plan is shown its author alone, as the kernel decides: another seat reads it as it reads an
/// id that names no gated act, so that its read tells nothing of the plan; and a read of it made
/// as the owner stops as not built, as the kernel stops it.
///
/// Scenario: a space where ana and bo are registered; ana plans the pause notice to cy, bo and
/// dee; then bo, one of its addresses, reads `gated-act-1` and `gated-act-9`, which names nothing,
/// as `agent/bo`; the owner reads `gated-act-1` as the owner; and ana reads `gated-act-9` (§5,
/// §8.1, §8.3).
///
/// Expected behavior:
/// - bo sees nothing of `gated-act-1`, as of `gated-act-9`;
/// - the owner's read stops as not built: a gated act read as the owner;
/// - ana's read of `gated-act-9` sees nothing.
#[test]
fn a_plan_is_shown_its_author_alone_and_another_seat_reads_it_as_no_such_act() {
    let world = world("planned-reach", 10, &["ana", "bo"]);
    receipt(acted(&world, "ana", PAUSE));

    let by_an_address = gated(&world, "bo", "gated-act-1");
    let of_nothing_by_bo = gated(&world, "bo", "gated-act-9");
    let by_the_owner = gated(&world, "owner", "gated-act-1");
    let of_nothing = gated(&world, "ana", "gated-act-9");

    let not_built = |what: &str| Err(Failed::NotBuilt(what.to_owned()));
    assert_eq!((by_an_address, of_nothing_by_bo), (Ok(None), Ok(None)));
    assert_eq!(
        by_the_owner,
        not_built(
            "a read made as the owner of a seat, a seat's head but the `owner` seat's, a seat's \
             news, a budget or a gated act, which this version does not build"
        )
    );
    assert_eq!(of_nothing, Ok(None));
}

/// What a plan says is read by its author's key: two authors who made their plans under one act id
/// are each shown their own.
///
/// Scenario: a space where ana and bo are registered; ana plans `ana's notice` to `agent/bo` under
/// the id `same`; then bo plans `bo's notice` to `agent/ana` under the same id; each reads the
/// gated act their own plan's answer names (§5; §9, clause 3).
///
/// Expected behavior:
/// - ana's plan waits as `gated-act-1` and bo's as `gated-act-2`;
/// - ana is shown `ana's notice`, and bo `bo's notice`.
#[test]
fn what_a_plan_says_is_read_by_its_author_s_key_where_two_authors_used_one_act_id() {
    let world = world("planned-authors", 10, &["ana", "bo"]);
    let by_ana = plan("same", "ana", &["bo"], "", "ana's notice");
    let by_bo = plan("same", "bo", &["ana"], "", "bo's notice");

    let opened: Vec<Vec<Fact>> = [("ana", &by_ana), ("bo", &by_bo)]
        .map(|(who, line)| receipt(acted(&world, who, line)).opened)
        .into();
    let said = |who: &str, id: &str| match gated(&world, who, id) {
        Ok(Some(Seen::Gated(seen))) => serde_json::to_string(&seen.text).unwrap(),
        other => panic!("{who} saw no gated act: {other:?}"),
    };

    let gated_act = |id: &str| vec![Fact::new(FactKind::GatedAct, text(id))];
    assert_eq!(opened, [gated_act("gated-act-1"), gated_act("gated-act-2")]);
    assert_eq!(
        [said("ana", "gated-act-1"), said("bo", "gated-act-2")],
        [r#""ana's notice""#, r#""bo's notice""#]
    );
}

/// A plan expires when it says it does; else at its deadline; else a day after it is made.
///
/// Scenario: a space where ana and bo are registered, at the time 1000; ana plans three notices to
/// `agent/bo`: the first stating the expiry 50000 and the deadline 70000, the second the deadline
/// 70000 alone, the third neither (§5).
///
/// Expected behavior:
/// - their answers say they expire at 50000, 70000 and 87400, a day after 1000;
/// - each read of their gated acts says the same.
#[test]
fn a_plan_expires_when_it_says_else_at_its_deadline_else_a_day_after_it_is_made() {
    let world = world("planned-expiry", 10, &["ana", "bo"]);
    world.at(1000);
    let lines = [
        plan(
            "e1",
            "ana",
            &["bo"],
            r#",["deadline","70000"],["expires","50000"]"#,
            "first",
        ),
        plan("e2", "ana", &["bo"], r#",["deadline","70000"]"#, "second"),
        plan("e3", "ana", &["bo"], "", "third"),
    ];

    let answered: Vec<Option<Natural>> = (lines.iter())
        .map(|line| {
            receipt(acted(&world, "ana", line))
                .plan
                .and_then(|plan| plan.expires)
        })
        .collect();
    let read: Vec<Natural> = ["gated-act-1", "gated-act-2", "gated-act-3"]
        .map(|id| state(&gated(&world, "ana", id)).1)
        .into();

    let at = [50_000_u64, 70_000, 87_400].map(Natural::from);
    assert_eq!(answered, at.clone().map(Some));
    assert_eq!(read, at);
}

/// A plan whose expiry is already past when it is made is made, waiting, and ends expired at the
/// courier's next pass.
///
/// Scenario: a space where ana and bo are registered, at the time 1000; ana plans a notice to
/// `agent/bo` stating the expiry 500, which has passed; ana reads its gated act and her head; the
/// courier passes over the space once; ana reads both again (§5, §6.2, §8.2).
///
/// Expected behavior:
/// - the plan is answered, as made, expiring at 500;
/// - the first read says it waits, expiring at 500, and her head has been served nothing;
/// - after the courier's pass, the read says it expired, at 500, and her head is served `ending`
///   of `gated-act-1`, alone.
#[test]
fn a_plan_whose_expiry_is_past_when_it_is_made_is_made_and_ends_expired_at_the_next_pass() {
    let world = world("planned-past", 10, &["ana", "bo"]);
    world.at(1000);
    let line = plan("x1", "ana", &["bo"], r#",["expires","500"]"#, "too late");

    let answer = receipt(acted(&world, "ana", &line));
    let before = state(&gated(&world, "ana", "gated-act-1"));
    let told_before = head(&world);
    world.react().unwrap();
    let after = state(&gated(&world, "ana", "gated-act-1"));
    let told_after = head(&world);

    let expires = Natural::from(500);
    let answered = answer.plan.and_then(|plan| plan.expires);
    assert_eq!(answered, Some(expires.clone()));
    assert_eq!(before, (Open::Known(GatedState::Waiting), expires.clone()));
    assert_eq!(after, (Open::Known(GatedState::Expired), expires));
    assert_eq!(told_before, []);
    assert_eq!(told_after, [to_ana(Item::Ending, "gated-act-1")]);
}

/// A plan's content is shown as the wire's digest of a content: one the wire wrote, as every act it
/// carries gives, as it is; one the kernel holds as its own text, as an act made in the kernel's
/// words gives, as the wire's digest of that text; and the form shown hashes to its plan's digest
/// in both.
///
/// Scenario: a space where ana and bo are registered; ana plans `first notice` to `agent/bo`
/// through the wire; then plans to `agent/bo`, in the kernel's words, a send whose content is the
/// text `second notice`, carrying that text as its content; ana reads `gated-act-1` and
/// `gated-act-2` (§5).
///
/// Expected behavior:
/// - the first form's content is the digest the wire wrote of the content `first notice`;
/// - the second form's content is the wire's digest of the text `second notice` as a content;
/// - the first form hashes to the digest its answer names, the second to the digest its verdict
///   names.
#[test]
fn a_plan_s_content_is_shown_as_the_wire_s_digest_whether_its_act_gave_one_or_its_text() {
    let world = world("planned-content", 10, &["ana", "bo"]);
    let line = plan("p1", "ana", &["bo"], "", "first notice");
    let Stated::Send(mut second) = send(agent("bo"), "second notice") else {
        panic!("a send");
    };
    second.plan = true;

    let first = receipt(acted(&world, "ana", &line));
    let second = made("ana", Some(agent("ana")), "k1", Stated::Send(second));
    let made = answered(
        world
            .machine
            .admit(&principal("ana"), &second, br#""second notice""#),
    );
    let firsts = form_seen(&gated(&world, "ana", "gated-act-1"));
    let seconds = form_seen(&gated(&world, "ana", "gated-act-2"));

    let digest_of = |said: &str| {
        Content::new(Value::String(said.to_owned()))
            .digest()
            .unwrap()
    };
    assert_eq!(firsts.content, digest_of("first notice"));
    assert_eq!(seconds.content, digest_of("second notice"));
    let first_digest = first.plan.map(|plan| plan.digest);
    assert_eq!(Some(firsts.digest().unwrap()), first_digest);
    let second_digest = match made {
        Ok(Admission::Landed { verdict, .. }) => verdict.receipt.map(|receipt| receipt.refers),
        other => panic!("the plan did not land: {other:?}"),
    };
    let Some(Referred::Plan(planned)) = second_digest else {
        panic!("the plan was answered {second_digest:?}");
    };
    assert_eq!(seconds.digest().unwrap().as_str(), planned.digest.0);
}

/// The form of the plan that a read of a gated act shows.
fn form_seen(seen: &Result<Option<Seen>, Failed>) -> Plan {
    match seen {
        Ok(Some(Seen::Gated(gated))) => (gated.plan.as_ref())
            .and_then(|plan| plan.form.clone())
            .unwrap_or_else(|| panic!("the read showed no form: {gated:?}")),
        other => panic!("the read saw no gated act: {other:?}"),
    }
}

/// A plan's form states its pairs in the order of their names, `about` among them, as the digest
/// its author's apply names covers them.
///
/// Scenario: a space where ana and bo are registered; ana plans `first` to bo stating `context`
/// `pause` and `deadline` 70000, then `second` to bo stating `about` `task-9` and `deadline` 70000;
/// she reads `gated-act-1` and `gated-act-2` (§5; §13, the read `{gated}`).
///
/// Expected behavior:
/// - the first form states `context`, then `deadline`;
/// - the second states `about`, then `deadline`.
#[test]
fn a_plan_s_form_states_its_pairs_in_the_order_of_their_names_about_among_them() {
    let world = world("planned-pairs", 10, &["ana", "bo"]);
    let first = plan(
        "r1",
        "ana",
        &["bo"],
        r#",["context","pause"],["deadline","70000"]"#,
        "first",
    );
    let about = r#",["about",["task","task-9"]],["deadline","70000"]"#;
    let second = plan("r2", "ana", &["bo"], about, "second");
    receipt(acted(&world, "ana", &first));
    receipt(acted(&world, "ana", &second));

    let stated = |id: &str| serde_json::to_value(form_seen(&gated(&world, "ana", id)).stated);
    assert_eq!(
        (
            stated("gated-act-1").unwrap(),
            stated("gated-act-2").unwrap()
        ),
        (
            serde_json::json!([["context", "pause"], ["deadline", "70000"]]),
            serde_json::json!([["about", "task-9"], ["deadline", "70000"]])
        )
    );
}
