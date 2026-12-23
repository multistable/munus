// SPDX-License-Identifier: Apache-2.0
//! Who can clear a refusal, `answers`, as an output, a problem and a reason's entry carry it: a known reason gives its own member, whatever its line carries.

use munus_wire::{Answers, Open, Outcome, Output, Problem, Reason, ReasonEntry, Refusal, Text};
use serde_json::{Value, json};

/// Returns the output of the command `send` that `refusal` refused.
fn refused(refusal: Refusal) -> Result<Output, munus_wire::Error> {
    let outcome = Outcome::Refusal {
        args: None,
        refusal,
    };
    Output::new(Text::new("send")?, outcome, Vec::new())
}

/// Returns the refusal that `output` carries, where it carries one.
fn refusal_of(output: &Output) -> Option<&Refusal> {
    match output.outcome() {
        Outcome::Refusal { refusal, .. } => Some(refusal),
        Outcome::Result { .. } => None,
    }
}

/// Returns the line of `value` with the field `answers` of its object at `at` set to `member`,
/// or taken away where `member` is `None`; none where no object is there.
fn with_answers(mut value: Value, at: &[&str], member: Option<&str>) -> Option<String> {
    let mut object = &mut value;
    for key in at {
        object = &mut object[*key];
    }
    let object = object.as_object_mut()?;
    match member {
        Some(member) => {
            object.insert("answers".to_owned(), json!(member));
        }
        None => {
            object.remove("answers");
        }
    }
    Some(value.to_string())
}

/// A refusal carries its reason's member beside its reason, in an output and in a problem, and
/// reads it back.
///
/// Scenario: the plane's refusals `full`, which an owner clears, `busy`, which the operator
/// clears, and `pair`, which the caller clears, each written as the output of `send` and as a
/// problem at 409.
///
/// Expected behavior:
/// - each line carries `answers` right after `reason`, as `owner`, `operator` and `caller`;
/// - each, read back, is the same, and its refusal gives the member as known.
#[test]
fn a_refusal_carries_its_reason_s_member_beside_its_reason_and_reads_it_back() {
    let made = [
        (Refusal::full(&[]), "owner"),
        (Refusal::busy(), "operator"),
        (Refusal::pair(), "caller"),
    ];
    for (refusal, member) in made {
        let reason = refusal.reason().clone();
        let output = refused(refusal.clone()).unwrap();
        let line = output.line().unwrap();
        let error = format!(r#""reason":{},"answers":"{member}","#, json!(reason));
        assert!(line.contains(&error), "{line}");
        let read: Output = serde_json::from_str(&line).unwrap();
        assert_eq!(read, output);
        let known = Answers::ALL
            .into_iter()
            .find(|known| known.name() == member);
        assert_eq!(
            refusal_of(&read).unwrap().answers(),
            known.map(Open::Known).as_ref()
        );
        let problem = Problem::new(refusal, 409, None).unwrap();
        let line = serde_json::to_string(&problem).unwrap();
        assert!(line.contains(&error), "{line}");
        assert_eq!(serde_json::from_str::<Problem>(&line).unwrap(), problem);
    }
}

/// A known reason gives its own member whether or not the line carries the field.
///
/// Scenario: the output and the problem of the refusal `full`, each read once with `answers`
/// taken away, as a writer before the field wrote them.
///
/// Expected behavior:
/// - each is read, and its refusal gives `owner`, the reason's member;
/// - each is the refusal the plane makes for `full`.
#[test]
fn a_known_reason_gives_its_own_member_whether_or_not_the_line_carries_it() {
    let output = refused(Refusal::full(&[])).unwrap();
    let line = with_answers(serde_json::to_value(&output).unwrap(), &["error"], None).unwrap();
    assert!(!line.contains("answers"));
    let read: Output = serde_json::from_str(&line).unwrap();
    assert_eq!(
        refusal_of(&read).unwrap().answers(),
        Some(&Open::Known(Answers::Owner))
    );
    assert_eq!(read, output);
    let problem = Problem::new(Refusal::full(&[]), 409, None).unwrap();
    let line = with_answers(serde_json::to_value(&problem).unwrap(), &[], None).unwrap();
    let read: Problem = serde_json::from_str(&line).unwrap();
    assert_eq!(read.refusal().answers(), Some(&Open::Known(Answers::Owner)));
    assert_eq!(read, problem);
}

/// A known reason that carries another member is read as its own, and written back so.
///
/// Scenario: the refusal `full`, whose member is `owner`, as an output, a problem and its
/// reason's entry, each carrying `caller`, and once a member this version does not know, as a
/// later version that moved the reason or added a member would write it.
///
/// Expected behavior:
/// - each is read, never refused for its member, and gives `owner`;
/// - each is the one the plane makes for `full`, and is written back with `owner`.
#[test]
fn a_known_reason_that_carries_another_member_is_read_as_its_own_and_written_back_so() {
    let output = refused(Refusal::full(&[])).unwrap();
    let problem = Problem::new(Refusal::full(&[]), 409, None).unwrap();
    let entry = ReasonEntry::from(Reason::Full);
    for member in ["caller", "a_later_member"] {
        let line = with_answers(
            serde_json::to_value(&output).unwrap(),
            &["error"],
            Some(member),
        )
        .unwrap();
        let read: Output = serde_json::from_str(&line).unwrap();
        let own = Some(&Open::Known(Answers::Owner));
        assert_eq!(refusal_of(&read).unwrap().answers(), own);
        assert_eq!(read, output);
        assert_eq!(read.line().unwrap(), output.line().unwrap());
        let line =
            with_answers(serde_json::to_value(&problem).unwrap(), &[], Some(member)).unwrap();
        let read: Problem = serde_json::from_str(&line).unwrap();
        assert_eq!(read.refusal().answers(), own);
        assert_eq!(
            serde_json::to_string(&read).unwrap(),
            serde_json::to_string(&problem).unwrap()
        );
        let line = with_answers(serde_json::to_value(&entry).unwrap(), &[], Some(member)).unwrap();
        let read: ReasonEntry = serde_json::from_str(&line).unwrap();
        assert_eq!(read.answers(), own);
        assert_eq!(read, entry);
    }
}

/// Each reason's refusal, as its constructor makes it, is written with its reason's member.
///
/// Scenario: a refusal of each reason of the registry, by the constructor the plane calls, its
/// texts of one letter, written as the output of `send`; the line is read as JSON, not by this
/// crate's reader, which gives a known reason its own member whatever the line carries.
///
/// Expected behavior:
/// - each line's `error.answers` is the name of its reason's member.
#[test]
fn each_reason_s_refusal_is_written_with_its_reason_s_member() {
    let one = Text::new("x").unwrap();
    for reason in Reason::ALL {
        let refusal = super::refusal_for(*reason, &one).unwrap();
        let line = refused(refusal).unwrap().line().unwrap();
        let written: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(
            written["error"]["answers"],
            reason.answers().name(),
            "{line}"
        );
    }
}

/// An unknown reason gives the member its line carried, known or not, or none.
///
/// Scenario: a problem of a reason this version does not know, read with `answers` as `owner`,
/// as a member a later version adds, and with none.
///
/// Expected behavior:
/// - the first gives `owner` as known, the second the text it carried, the third none;
/// - each is written back as it was read.
#[test]
fn an_unknown_reason_gives_the_member_its_line_carried_or_none() {
    let problem = json!({
        "type": "https://example.org/a-later-address/a_later_reason",
        "status": 409,
        "title": "A refusal that a later version gives.",
        "code": "refused",
        "reason": "a_later_reason",
        "details": {},
        "fix": "Do what a later version says."
    });
    let read = |member: Option<&str>| {
        let line = with_answers(problem.clone(), &[], member).unwrap();
        let read: Problem = serde_json::from_str(&line).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&serde_json::to_string(&read).unwrap()).unwrap(),
            serde_json::from_str::<Value>(&line).unwrap()
        );
        read.refusal().answers().cloned()
    };
    assert_eq!(read(Some("owner")), Some(Open::Known(Answers::Owner)));
    let later = read(Some("a_later_member")).unwrap();
    assert!(matches!(&later, Open::Unknown(text) if text.as_str() == "a_later_member"));
    assert_eq!(read(None), None);
}

/// A reason's entry says who can clear it, and its meaning is the member's clause.
///
/// Scenario: the entries of `hops`, which an owner clears, and `store_ahead`, which the operator
/// clears.
///
/// Expected behavior:
/// - each entry carries its member as `answers`, and reads back as the same entry;
/// - the members' meanings are the three clauses of the field's sentence.
#[test]
fn a_reason_s_entry_says_who_can_clear_it() {
    for (reason, member) in [(Reason::Hops, "owner"), (Reason::StoreAhead, "operator")] {
        let entry = ReasonEntry::from(reason);
        assert_eq!(entry.answers(), Some(&Open::Known(reason.answers())));
        let value = serde_json::to_value(&entry).unwrap();
        assert_eq!(value["answers"], member);
        assert_eq!(serde_json::from_value::<ReasonEntry>(value).unwrap(), entry);
    }
    assert_eq!(
        Answers::ALL.map(Answers::meaning),
        [
            "Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.",
            "Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.",
            "The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.",
        ]
    );
}
