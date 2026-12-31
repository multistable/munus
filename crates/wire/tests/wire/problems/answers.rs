// SPDX-License-Identifier: Apache-2.0
//! Who can clear a refusal, `answers`, as an output, a problem, a reason's entry and a leaf's refusal carry it: a line keeps the member it carries, reads what is no member's name as none, and a known reason gives its own where it carries none.

use munus_wire::{
    Answers, LeafError, Open, Outcome, Output, Problem, Reason, ReasonEntry, Refusal, Text,
};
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
        let known = (Answers::ALL.iter().copied()).find(|known| known.name() == member);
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

/// A known reason that carries another member keeps it, and is written back with it.
///
/// Scenario: the refusal `full`, whose member is `owner`, as an output, a problem and its
/// reason's entry, each carrying `caller`, and once a member this version does not know, as a
/// later version that moved the reason or added a member would write it.
///
/// Expected behavior:
/// - each is read, never refused for its member, and gives the member it carried: `caller` as
///   known, the later member as its text;
/// - each is written back as it was read, with that member.
#[test]
fn a_known_reason_that_carries_another_member_keeps_it_and_is_written_back_with_it() {
    let output = serde_json::to_value(refused(Refusal::full(&[])).unwrap()).unwrap();
    let problem =
        serde_json::to_value(Problem::new(Refusal::full(&[]), 409, None).unwrap()).unwrap();
    let entry = serde_json::to_value(ReasonEntry::from(Reason::Full)).unwrap();
    for member in ["caller", "a_later_member"] {
        let carried = |answers: Option<&Open<Answers>>| match answers {
            Some(Open::Known(known)) => known.name() == member,
            Some(Open::Unknown(text)) => text.as_str() == member,
            None => false,
        };
        let line = with_answers(output.clone(), &["error"], Some(member)).unwrap();
        let read: Output = serde_json::from_str(&line).unwrap();
        assert!(carried(refusal_of(&read).unwrap().answers()), "{line}");
        assert_eq!(read.line().unwrap().trim_end(), line);
        let line = with_answers(problem.clone(), &[], Some(member)).unwrap();
        let read: Problem = serde_json::from_str(&line).unwrap();
        assert!(carried(read.refusal().answers()), "{line}");
        assert_eq!(serde_json::to_string(&read).unwrap(), line);
        let line = with_answers(entry.clone(), &[], Some(member)).unwrap();
        let read: ReasonEntry = serde_json::from_str(&line).unwrap();
        assert!(carried(read.answers()), "{line}");
        assert_eq!(serde_json::to_string(&read).unwrap(), line);
    }
}

/// Each reason's refusal, as its constructor makes it, is written with its reason's member.
///
/// Scenario: a refusal of each reason of the registry, by the constructor the plane calls, its
/// texts of one letter, written as the output of `send`; the line is read as JSON, not by this
/// crate's reader, which keeps whatever member a line carries.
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
        (Answers::ALL.iter().copied())
            .map(Answers::meaning)
            .collect::<Vec<&str>>(),
        [
            "Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.",
            "Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.",
            "The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.",
        ]
    );
}

/// A leaf's refusal names who can clear it beside its fix, and a line read keeps the member it
/// carries.
///
/// Scenario: the refusal of each reason of the registry as a leaf gives it; then the leaf's
/// refusal `busy` read with `answers` as a member this version does not know, and with none; and a
/// reason this version does not know, read with none.
///
/// Expected behavior:
/// - each is written with `answers`, its reason's member, between its reason and its fix, and
///   gives that member;
/// - read back, the later member is kept as its text, a known reason without one gives its own,
///   and the unknown reason without one gives none.
#[test]
fn a_leaf_s_refusal_names_who_can_clear_it_beside_its_fix() {
    for reason in Reason::ALL {
        let error = LeafError::from(*reason);
        assert_eq!(error.answers(), Some(&Open::Known(reason.answers())));
        let line = serde_json::to_string(&error).unwrap();
        let beside = format!(r#","answers":"{}","fix":"#, reason.answers().name());
        assert!(line.contains(&beside), "{line}");
    }
    let busy = serde_json::to_value(LeafError::from(Reason::Busy)).unwrap();
    let later = with_answers(busy.clone(), &[], Some("a_later_member")).unwrap();
    let read: LeafError = serde_json::from_str(&later).unwrap();
    assert!(
        matches!(read.answers(), Some(Open::Unknown(text)) if text.as_str() == "a_later_member")
    );
    assert_eq!(serde_json::to_string(&read).unwrap(), later);
    let older = with_answers(busy, &[], None).unwrap();
    let read: LeafError = serde_json::from_str(&older).unwrap();
    assert_eq!(read.answers(), Some(&Open::Known(Answers::Operator)));
    let unknown =
        r#"{"code":"refused","reason":"a_later_reason","fix":"Do as a later version says."}"#;
    let read: LeafError = serde_json::from_str(unknown).unwrap();
    assert_eq!(read.answers(), None);
    assert_eq!(serde_json::to_string(&read).unwrap(), unknown);
}

/// What a line holds as `answers` that is no member's name reads as none carried, in each line
/// that carries the field, so that a known reason gives its own and the line is read.
///
/// Scenario: `answers` set to `null`, a number, an object, a list, the empty text and `Owner`, a
/// text that is no name, in the output of `send` refused `full`, the problem of `busy`, the entry
/// of `hops` and a leaf's refusal `busy`; and in a problem of a reason this version does not know.
///
/// Expected behavior:
/// - each line is read, and gives its known reason's own member: `owner`, `operator`, `owner`
///   and `operator`;
/// - the unknown reason gives none;
/// - each known line is written back with its reason's member.
#[test]
fn what_is_no_member_s_name_reads_as_none_carried() {
    let carried = [
        Value::Null,
        json!(1),
        json!({"member": "owner"}),
        json!(["owner"]),
        json!(""),
        json!("Owner"),
    ];
    let set = |mut line: Value, at: &[&str], member: &Value| {
        let mut object = &mut line;
        for key in at {
            object = &mut object[*key];
        }
        object["answers"] = member.clone();
        line.to_string()
    };
    let output = serde_json::to_value(refused(Refusal::full(&[])).unwrap()).unwrap();
    let problem = serde_json::to_value(Problem::new(Refusal::busy(), 503, None).unwrap()).unwrap();
    let entry = serde_json::to_value(ReasonEntry::from(Reason::Hops)).unwrap();
    let leaf = serde_json::to_value(LeafError::from(Reason::Busy)).unwrap();
    let mut unknown = problem.clone();
    unknown["reason"] = json!("a_later_reason");
    unknown["type"] = json!("https://example.org/a-later-address/a_later_reason");
    for member in &carried {
        let read: Output = serde_json::from_str(&set(output.clone(), &["error"], member)).unwrap();
        assert_eq!(
            refusal_of(&read).unwrap().answers(),
            Some(&Open::Known(Answers::Owner))
        );
        assert_eq!(serde_json::to_value(&read).unwrap(), output);
        let read: Problem = serde_json::from_str(&set(problem.clone(), &[], member)).unwrap();
        assert_eq!(
            read.refusal().answers(),
            Some(&Open::Known(Answers::Operator))
        );
        assert_eq!(serde_json::to_value(&read).unwrap(), problem);
        let read: ReasonEntry = serde_json::from_str(&set(entry.clone(), &[], member)).unwrap();
        assert_eq!(read.answers(), Some(&Open::Known(Answers::Owner)));
        assert_eq!(serde_json::to_value(&read).unwrap(), entry);
        let read: LeafError = serde_json::from_str(&set(leaf.clone(), &[], member)).unwrap();
        assert_eq!(read.answers(), Some(&Open::Known(Answers::Operator)));
        assert_eq!(serde_json::to_value(&read).unwrap(), leaf);
        let read: Problem = serde_json::from_str(&set(unknown.clone(), &[], member)).unwrap();
        assert_eq!(read.refusal().answers(), None, "{member}");
    }
}
