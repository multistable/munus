// SPDX-License-Identifier: Apache-2.0
//! A clause of the space's charter, which an owner's limit puts, and the lines its entry says:
//! spelled and read back whole, under the key its name makes; a clause of another scope refused;
//! and a share read only in its reduced form.

use kernel::shape::envelope::{Declared, Said};
use kernel::shape::ledger::{Entry, Fact, Name, Space, Time};
use kernel::shape::rules::{
    Bound, Clause, Effect, Gate, Installation, Layer, Line, Modal, Reads, RolloutState, Scope,
    Share,
};
use munus_machine::spell::{self, NotSpelled, Unread};

use super::values::{entries, id, keys, principal};

/// The name `text`.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// The owner's clause of the charter on `guard`, in the space `work`, reading `bound`, with
/// `effect`.
fn clause(guard: &str, bound: Bound, effect: Effect) -> Clause {
    Clause {
        name: name(guard),
        scope: Scope::Space(Space(name("work"))),
        layer: Layer::Charter,
        modal: Modal::MustNot,
        rollout: RolloutState::Enforce,
        reads: Reads::Line(Line { bound }),
        effect,
    }
}

/// A share of `parts` of `of`.
fn share(parts: u64, of: u64) -> Bound {
    Bound::Share(Share::new(parts, of).expect("a share"))
}

/// Each clause an owner's limit puts reads back whole, under the key its name makes, and so does
/// the entry that says its lines; a clause of a scope other than a space is not spelled.
///
/// Scenario: clauses of the charter of `work`: `hops` reading a count of 1, refusing;
/// `unattended` reading a count of 20, gating on the cap; `rate` reading 30 over 3,600 seconds;
/// `repeats` reading a length of 10; and `share` reading 1 of 2; one of the grammar that reads
/// nothing and gates on ana's approval, `may`, logged; the clause on hops of the installation; and
/// an entry whose `lines` say hops at 1 and share at 1 of 2 (§6.7).
///
/// Expected behavior:
/// - each clause of the space is written under `clause <name>`, with the keys it was given, and
///   reads back equal; the one of `hops` in the bytes pinned here;
/// - the entry reads back equal;
/// - the clause of the installation is refused, as a clause of a scope other than a space.
#[test]
fn a_clause_reads_back_whole_under_its_name_and_one_of_another_scope_is_not_spelled() {
    let hops = clause("hops", Bound::Count(1), Effect::Refuse);
    let clauses = [
        hops.clone(),
        clause("unattended", Bound::Count(20), Effect::Gate(Gate::Cap)),
        clause(
            "rate",
            Bound::PerWindow {
                count: 30,
                window: Time(3_600),
            },
            Effect::Refuse,
        ),
        clause("repeats", Bound::Length(Time(10)), Effect::Refuse),
        clause("share", share(1, 2), Effect::Refuse),
        Clause {
            layer: Layer::Grammar,
            modal: Modal::May,
            rollout: RolloutState::Log,
            reads: Reads::Nothing,
            effect: Effect::Gate(Gate::Approval(vec![principal("ana")])),
            ..clause("gate", Bound::Count(0), Effect::Refuse)
        },
    ];
    let installed = Clause {
        scope: Scope::Installation(Installation(name("plane"))),
        ..hops.clone()
    };
    let entry = Entry {
        declared: Declared {
            said: vec![Said::Name(name("limit"))],
            fields: vec![(
                name("lines"),
                Said::Lines(vec![
                    (
                        name("hops"),
                        Line {
                            bound: Bound::Count(1),
                        },
                    ),
                    (name("share"), Line { bound: share(1, 2) }),
                ]),
            )],
            ..entries()[0].declared.clone()
        },
        ..entries()[0].clone()
    };

    let spelled: Vec<_> = clauses
        .iter()
        .map(|clause| {
            let written = spell::fact(&Fact::Clause(clause.clone()), keys())
                .map_err(|NotSpelled(kind)| kind.to_owned())?;
            let read = spell::read_fact(&written.written).map_err(|Unread(what)| what)?;
            Ok::<_, String>((written.id, written.keys, read))
        })
        .collect();
    let pinned = spell::fact(&Fact::Clause(hops), keys()).map(|fact| fact.written);

    assert_eq!(
        spelled,
        clauses
            .iter()
            .map(|clause| Ok((
                id(&format!("clause {}", clause.name.0)),
                keys(),
                Fact::Clause(clause.clone())
            )))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        pinned.map(String::from_utf8),
        Ok(Ok(r#"{"spelling":6,"clause":{"name":"hops","scope":{"Space":"work"},"layer":"Charter","modal":"MustNot","rollout":"Enforce","reads":{"Line":{"bound":{"Count":1}}},"effect":"Refuse"}}"#.to_owned()))
    );
    assert_eq!(spell::read_entry(&spell::entry(&entry)), Ok(entry));
    assert_eq!(
        spell::fact(&Fact::Clause(installed), keys()).map(|fact| fact.id),
        Err(NotSpelled("a clause of a scope other than a space"))
    );
}

/// A share reads back only as the pair of its reduced parts, so that one share has one spelling.
///
/// Scenario: the bytes of the clause on share at 1 of 2, its share written as `[1, 2]`; and the
/// same bytes with the share written `[2, 4]` (§6.7, `share`).
///
/// Expected behavior:
/// - the share is written `[1,2]`;
/// - the clause with `[2, 4]` is refused at its line's bound, naming the share in no reduced form.
#[test]
fn a_share_reads_back_only_in_its_reduced_form() {
    let written = spell::fact(
        &Fact::Clause(clause("share", share(1, 2), Effect::Refuse)),
        keys(),
    )
    .map_or_default(|fact| String::from_utf8_lossy(&fact.written).into_owned());

    let unreduced = written.replace("[1,2]", "[2,4]");

    assert!(written.contains(r#""Share":[1,2]"#), "{written}");
    assert_eq!(
        spell::read_fact(unreduced.as_bytes()),
        Err(Unread(
            "reads: bound: the share 2 of 4, in no reduced form".to_owned()
        ))
    );
}
