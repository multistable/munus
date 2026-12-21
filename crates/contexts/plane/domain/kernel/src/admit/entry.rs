// SPDX-License-Identifier: Apache-2.0
//! The verdict an act's checks end in (§1.1, §8.1, step 6): its entries, each stamped with the
//! revision after the one before it, from the one its answers were read at, or its refusal,
//! which makes none; and the plane's own entry for a reaction the act makes true, with the id
//! derived for it (§8.2). A retry under an act's id that finds it recorded ends in [`retry`].

pub mod retry;

use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::ledger::order::next;
use crate::parties::acting;
use crate::parties::capacity::InCapacity;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::envelope::Declared;
use crate::shape::ledger::{Bookmark, Effect, Entry, Fact, Generation, Id, Name, Outcome, Time};
use crate::shape::machine::{Reaction, Receipt, Refusal, Values};
use crate::shape::parties::{Author, Plane, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Live, Seat};
use crate::shape::turn::Served;

/// Who makes an act that the scope's owner may make in no seat, and any principal as a seat it
/// attends: its author and, made as a seat, that seat with every registration by which its author
/// attends it, in the order of their takes; or its refusal.
pub type Authored<'m> = Result<(Author, Option<(&'m Seat, Vec<Live>)>), Verdict>;

/// Returns who makes an act that the scope's owner may make in no seat, and any principal as a
/// seat it attends (§1.1, §2, §12): made as a seat its author does not attend, or in no seat by
/// another than the owner, it is refused `not_holder`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a chain that is
/// another principal's, or not among the seat's holders (`acting::made_as`).
pub fn by_owner_or_seat<'m>(
    made: &'m Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Authored<'m>, Stop> {
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    match &made.seat {
        Some(seat) => Ok(by_seat(seat, principal, round)?
            .map(|(author, registrations)| (author, Some((seat, registrations))))),
        None if owner.as_ref() == Some(principal) => {
            Ok(Ok((Author::Owner(principal.clone()), None)))
        }
        None => Ok(Err(refused("not_holder", None))),
    }
}

/// Returns who makes an act as `seat`, in no capacity it names (§1.1, §2): its author and every
/// registration by which its author attends the seat, in the order of their takes; or, made as a
/// seat its author does not attend, its refusal `not_holder`.
///
/// # Errors
///
/// As [`by_owner_or_seat`].
pub fn by_seat(
    seat: &Seat,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Result<(Author, Vec<Live>), Verdict>, Stop> {
    let found = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
    let holders = round.need::<kind::Holders>(seat.clone())?;
    let Some(attending) = acting::made_as(principal, seat, found.as_ref(), holders)? else {
        return Ok(Err(refused("not_holder", None)));
    };
    let author = attending.author(&InCapacity::Alone);
    Ok(Ok((
        author,
        attending.registrations().into_iter().cloned().collect(),
    )))
}

/// The entry an admitted act records (§1.1): it takes the revision after `at`, the one its
/// answers were read at, and states what its act stated.
#[must_use]
pub fn entry(made: &Made, author: Author, at: Bookmark, now: Time, effects: &[&Id]) -> Entry {
    stating(made, author, made.stated.declared(), next(at), now, effects)
}

/// The entry an admitted act records at the place `at` (§1.1), stating `declared`: what its act
/// stated, with what its decider adds of what it records.
#[must_use]
pub fn stating(
    made: &Made,
    author: Author,
    declared: Declared,
    at: Bookmark,
    now: Time,
    effects: &[&Id],
) -> Entry {
    Entry {
        generation: at.generation,
        revision: at.revision,
        time: now,
        author,
        act: made.stated.act(),
        declared,
        id: made.id.clone(),
        digest: made.digest.clone(),
        outcome: Outcome::Admitted,
        effects: effects
            .iter()
            .map(|fact| Effect::from((*fact).clone()))
            .collect(),
    }
}

/// The plane's own entry for `reaction` at the place `at`, stating `declared`, on the facts of
/// `effects`, the first of which it acts on (§8.2): applied, due at `now`, the act's step that
/// makes it true, under the id derived from it.
#[must_use]
pub fn reaction(
    reaction: Reaction,
    declared: Declared,
    at: Bookmark,
    now: Time,
    effects: &[&Id],
) -> Entry {
    repeated(reaction, declared, (at, now), effects, 1)
}

/// The plane's own entry for the `count`th `reaction` on the facts of `effects` in one generation,
/// as [`reaction`] makes the first: a reaction that repeats without moving the generation derives
/// its id from its count too, so that each is recorded under an id of its own (§8.2).
#[must_use]
pub fn repeated(
    reaction: Reaction,
    declared: Declared,
    (at, now): (Bookmark, Time),
    effects: &[&Id],
    count: u32,
) -> Entry {
    let on: Vec<&str> = effects
        .iter()
        .map(|fact| fact.0.as_str())
        .chain(declared.said.iter().filter_map(|said| match said {
            crate::shape::envelope::Said::Name(name) => Some(name.0.as_str()),
            crate::shape::envelope::Said::Seat(_)
            | crate::shape::envelope::Said::Seats(_)
            | crate::shape::envelope::Said::Digest(_)
            | crate::shape::envelope::Said::Number(_)
            | crate::shape::envelope::Said::Waits(_)
            | crate::shape::envelope::Said::Lines(_) => None,
        }))
        .collect();
    let id = derived(reaction, &on, at.generation, count);
    Entry {
        generation: at.generation,
        revision: at.revision,
        time: now,
        author: Author::Plane(Plane),
        act: crate::shape::act::Act::Reaction(reaction),
        // No client made a reaction, so no digest of what one said binds its id: its derived id
        // stands for both.
        digest: crate::shape::ledger::Digest(id.0.clone()),
        id,
        declared,
        outcome: Outcome::Applied { due: now },
        effects: effects
            .iter()
            .map(|fact| Effect::from((*fact).clone()))
            .collect(),
    }
}

/// The plane's own entry for the `count`th `reaction` on `fact`, as [`repeated`] makes it, its id
/// derived from what names it, `named`, in the fact's place: several things owe a wake on one task,
/// each named by what arrived, each called and answered on its own count (§8.2; §8.4, rule 7).
/// Where `named` is the fact, it is the entry [`repeated`] makes.
#[must_use]
pub fn named(
    reaction: Reaction,
    declared: Declared,
    (at, now): (Bookmark, Time),
    (fact, named): (&Id, &Id),
    count: u32,
) -> Entry {
    let mut entry = repeated(reaction, declared, (at, now), &[named], count);
    entry.effects = alloc::vec![Effect::from(fact.clone())];
    entry
}

/// Returns the id the plane derives for a reaction (§8.2): from its kind, what it acts on and
/// the space's generation, and from its count where it repeats without moving the generation.
#[must_use]
pub fn derived(reaction: Reaction, on: &[&str], generation: Generation, count: u32) -> Id {
    Id(format!(
        "{}:{}:{}:{}",
        reaction.word(),
        on.join("/"),
        generation.0,
        count
    ))
}

/// The verdict of an act admitted with `entry`, the facts it makes, what it serves and what it
/// answers its author; nothing fell due on its way, it lands nothing and nothing follows it, and
/// it moves no budget, no measure and no turn.
#[must_use]
pub fn admitted(
    entry: Entry,
    facts: Vec<Fact>,
    heads: Vec<Served>,
    receipt: Option<Receipt>,
) -> Verdict {
    Verdict {
        due: Vec::new(),
        landed: None,
        act: Ok(entry),
        follows: Vec::new(),
        facts,
        measures: Vec::new(),
        budgets: Vec::new(),
        heads,
        turns: Vec::new(),
        receipt,
        signals: Vec::new(),
        worked: None,
        doors: Vec::new(),
        ended: Vec::new(),
        retried: false,
    }
}

/// The verdict of a retry that found its act recorded under its key with the same digest (§8.1,
/// step 2): `entry`, the act's own entry as recorded, and `receipt`, what it answered; it appends
/// nothing and carries nothing else.
#[must_use]
pub fn retried(entry: Entry, receipt: Option<Receipt>) -> Verdict {
    let mut verdict = admitted(entry, Vec::new(), Vec::new(), receipt);
    verdict.retried = true;
    verdict
}

/// The verdict of an act refused with `code`, under the guard `rule` where one refused it
/// (§8.1): it makes no entry, nothing fell due on its way, and so it carries nothing else.
#[must_use]
pub fn refused(code: &str, rule: Option<&str>) -> Verdict {
    refusal(code, rule, Values::None)
}

/// The verdict of an act refused with `code` where a lookup missed, with the nearest valid values
/// (§8.1): it makes no entry, and nothing fell due on its way.
#[must_use]
pub fn missed(code: &str, nearest: Vec<Name>) -> Verdict {
    refusal(code, None, Values::Nearest(nearest))
}

/// The verdict of a send refused `undeclared` at `address`, whose role is not declared, naming the
/// address with the declared roles of `roles` nearest its role (§3.1, §8.1): it makes no entry,
/// and nothing fell due on its way.
#[must_use]
pub fn undeclared_at(address: &Seat, roles: &[Name]) -> Verdict {
    let values = Values::Missed {
        address: Box::new(address.clone()),
        nearest: crate::admit::nearest::nearest(&address.role, roles),
    };
    refusal("undeclared", None, values)
}

/// The verdict of an act refused `selection_repeats` where `seats` names a seat more than once,
/// naming the one whose second mention comes first (§4.7): it makes no entry, and nothing fell due
/// on its way; none where each is named once.
#[must_use]
pub fn named_twice(seats: &[Seat]) -> Option<Verdict> {
    crate::saying::selection::repeated(seats).map(|twice| {
        let values = Values::Address(Box::new(twice.clone()));
        refusal("selection_repeats", None, values)
    })
}

/// The verdict of a refusal with its code, its rule and the values its case asks for.
#[must_use]
pub fn refusal(code: &str, rule: Option<&str>, values: Values) -> Verdict {
    Verdict {
        due: Vec::new(),
        landed: None,
        act: Err(Refusal {
            code: Name(code.into()),
            rule: rule.map(|rule| Name(rule.into())),
            values,
        }),
        follows: Vec::new(),
        facts: Vec::new(),
        measures: Vec::new(),
        budgets: Vec::new(),
        heads: Vec::new(),
        turns: Vec::new(),
        receipt: None,
        signals: Vec::new(),
        worked: None,
        doors: Vec::new(),
        ended: Vec::new(),
        retried: false,
    }
}
