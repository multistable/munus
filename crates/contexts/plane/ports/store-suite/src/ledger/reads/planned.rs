// SPDX-License-Identifier: Apache-2.0
//! A plan's two facts, beside the clause of reads by party (§5): the gated act it waits as, kept
//! under the keys the kernel gives it, is found by its id and by its author's seat, and falls due
//! at its expiry while it waits and at no time once it is applied or ended; its index, which no
//! entry names and the kernel gives no key, is found by its id, which holds blanks, alone. What a
//! waiting plan counts in is among its keys; what a store counts of it, the measure clauses hold.

use kernel::ledger::keys::{self, With};
use kernel::saying::stamp;
use kernel::shape::act::{Ending, Form, Gated, Opens, Plan, Waiting, Waits};
use kernel::shape::ledger::{Digest, Generation, Space, Time};
use kernel::shape::parties::{Author, Party};
use kernel::time::gated;
use store::{By, Era, Keys, Ledger};

use crate::calls::{commit, found};
use crate::fixture::{at, entry, fact, id, made, seat, step};
use crate::judge;

/// When the plan expires.
const EXPIRES: u64 = 90_000;

/// The id of the plan's index: `plan`, its seat's kept form and its digest, each after a blank.
const INDEX: &str =
    "plan 1:a5:agent1:p sha256:0000000000000000000000000000000000000000000000000000000000000001";

/// Returns the gated act `gated-act-<n>` of `author`'s plan under the act `p<n>` to the seats `cy`
/// and `bo`, waiting for its `apply` until [`EXPIRES`].
fn waiting(author: &Author, own: &kernel::shape::seats::Seat, n: u8) -> Waiting {
    let digest = |d: u8| Digest(format!("sha256:{}", format!("{d:x}").repeat(64)));
    let form = Form {
        seat: own.clone(),
        to: vec![seat("cy"), seat("bo")],
        content: digest(n + 1),
        epoch: Generation(1),
        deadline: None,
        copies: 1,
        about: None,
        set: None,
        context: None,
    };
    Waiting {
        id: id(&format!("gated-act-{n}")),
        act: id(&format!("p{n}")),
        author: author.clone(),
        digest: digest(n + 3),
        waits: Waits::Apply,
        expires: Time(EXPIRES),
        admitted: Time(1),
        opens: Opens::Plan(Plan {
            form,
            digest: digest(n),
            selection: digest(n + 5),
            deadline: Time(1_209_601),
            parent: None,
            stamp: stamp::stamped(None),
            turn: None,
        }),
    }
}

/// The keys the kernel gives `gated`.
fn keyed(gated: &Gated) -> Keys {
    keys::of(
        &kernel::shape::ledger::Fact::Gated(gated.clone()),
        &With::default(),
    )
}

/// The rows a read finds of the two gated acts, each written as given.
fn rows<'a>(one: &'a [u8], two: &'a [u8]) -> [(&'static str, &'a [u8]); 2] {
    [("gated-act-1", one), ("gated-act-2", two)]
}

/// Holds that two plans' gated acts land in the space `s`, beside the first's index, as the fifth
/// and sixth entries by `author`, and are found by their ids, by their author's seat and by their
/// expiry, and not by an address of the plans nor before their expiry; that once the second is
/// applied, as the seventh, it is found by its id and its author's seat as it passed, and no longer
/// falls due; that once the first ended, expiring, as the eighth, neither falls due at any time;
/// and that the index is found by its id throughout.
pub(super) async fn plans<L: Ledger>(
    store: &L,
    (s, era, author): (&Space, Era, &Author),
) -> Result<(), String> {
    let Author::Principal { seat: own, .. } = author else {
        return Err("the plans' author acts as no seat".to_owned());
    };
    let party = || By::Party(Party::Seat(own.clone()));
    let [first, second] = [1, 2].map(|n| waiting(author, own, n));
    let waits = |plan: &Waiting| keyed(&Gated::Waiting(plan.clone()));
    let entries = vec![
        entry(at(1, 5), 1, author, "p1", b"p1"),
        entry(at(1, 6), 1, author, "p2", b"p2"),
    ];
    let facts = vec![
        made("gated-act-1", b"waits", waits(&first)),
        made("gated-act-2", b"waits", waits(&second)),
        made(INDEX, b"index", Keys::default()),
    ];
    let landed = commit(store, step(s, era, at(1, 4), entries, facts)).await;
    judge::landed(&landed, at(1, 6))?;
    found(
        store,
        s,
        By::Facts(vec![id("gated-act-2")]),
        &[("gated-act-2", b"waits")],
    )
    .await?;
    found(store, s, party(), &rows(b"waits", b"waits")).await?;
    found(store, s, By::Party(Party::Seat(seat("bo"))), &[]).await?;
    found(store, s, By::Due(Time(EXPIRES - 1)), &[]).await?;
    found(store, s, By::Due(Time(EXPIRES)), &rows(b"waits", b"waits")).await?;
    found(store, s, By::Facts(vec![id(INDEX)]), &[(INDEX, b"index")]).await?;
    let applied = Gated::Passed(gated::passed(second, Time(10)));
    let moved = vec![fact("gated-act-2", b"applied", keyed(&applied))];
    let apply = vec![entry(at(1, 7), 10, author, "a2", b"a2")];
    judge::landed(
        &commit(store, step(s, era, at(1, 6), apply, moved)).await,
        at(1, 7),
    )?;
    found(
        store,
        s,
        By::Facts(vec![id("gated-act-2")]),
        &[("gated-act-2", b"applied")],
    )
    .await?;
    found(store, s, party(), &rows(b"waits", b"applied")).await?;
    found(
        store,
        s,
        By::Due(Time(EXPIRES)),
        &[("gated-act-1", b"waits")],
    )
    .await?;
    let ended = Gated::Ended(gated::ended(first, Time(EXPIRES), Ending::Expired));
    let moved = vec![fact("gated-act-1", b"expired", keyed(&ended))];
    let plane = vec![entry(at(1, 8), EXPIRES, author, "x1", b"x1")];
    judge::landed(
        &commit(store, step(s, era, at(1, 7), plane, moved)).await,
        at(1, 8),
    )?;
    found(
        store,
        s,
        By::Facts(vec![id("gated-act-1")]),
        &[("gated-act-1", b"expired")],
    )
    .await?;
    found(store, s, party(), &rows(b"expired", b"applied")).await?;
    found(store, s, By::Due(Time(EXPIRES * 10)), &[]).await?;
    found(store, s, By::Facts(vec![id(INDEX)]), &[(INDEX, b"index")]).await?;
    Ok(())
}
