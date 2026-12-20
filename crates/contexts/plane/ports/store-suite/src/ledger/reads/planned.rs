// SPDX-License-Identifier: Apache-2.0
//! A plan's two facts, beside the clause of reads by party (§5): the gated act it waits as, kept
//! under the keys the kernel gives it, is found by its id and by its author's seat, and falls due
//! at its expiry while it waits and at no time once it ended; its index, which no entry names and
//! the kernel gives no key, is found by its id, which holds blanks, alone.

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

/// Returns the gated act of `author`'s plan to the seats `cy` and `bo`, waiting for its `apply`
/// until [`EXPIRES`].
fn waiting(author: &Author, own: &kernel::shape::seats::Seat) -> Waiting {
    let digest = |n: u8| Digest(format!("sha256:{}", format!("{n:x}").repeat(64)));
    let form = Form {
        seat: own.clone(),
        to: vec![seat("cy"), seat("bo")],
        content: digest(2),
        epoch: Generation(1),
        deadline: None,
        copies: 1,
        about: None,
        set: None,
        context: None,
    };
    Waiting {
        id: id("gated act-1"),
        act: id("p1"),
        author: author.clone(),
        digest: digest(3),
        waits: Waits::Apply,
        expires: Time(EXPIRES),
        admitted: Time(1),
        opens: Opens::Plan(Plan {
            form,
            digest: digest(1),
            selection: digest(4),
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

/// Holds that a plan's gated act lands in the space `s`, beside its index, as the fifth step by
/// `author`, and is found by its id, by its author's seat and by its expiry, and not by an address
/// of the plan nor before its expiry; and that once it ended, expiring, as the sixth step, it is
/// found by its id and its author's seat as it ended, and falls due at no time; the index is found
/// by its id throughout.
pub(super) async fn plans<L: Ledger>(
    store: &L,
    (s, era, author): (&Space, Era, &Author),
) -> Result<(), String> {
    let Author::Principal { seat: own, .. } = author else {
        return Err("the plan's author acts as no seat".to_owned());
    };
    let plan = waiting(author, own);
    let waits = Gated::Waiting(plan.clone());
    let index = made(INDEX, b"index", Keys::default());
    let entries = vec![entry(at(1, 5), 1, author, "p1", b"p1")];
    let facts = vec![made("gated act-1", b"waits", keyed(&waits)), index];
    judge::landed(
        &commit(store, step(s, era, at(1, 4), entries, facts)).await,
        at(1, 5),
    )?;
    let gated_act = || By::Facts(vec![id("gated act-1")]);
    found(store, s, gated_act(), &[("gated act-1", b"waits")]).await?;
    found(
        store,
        s,
        By::Party(Party::Seat(own.clone())),
        &[("gated act-1", b"waits")],
    )
    .await?;
    found(store, s, By::Party(Party::Seat(seat("bo"))), &[]).await?;
    found(store, s, By::Due(Time(EXPIRES - 1)), &[]).await?;
    found(
        store,
        s,
        By::Due(Time(EXPIRES)),
        &[("gated act-1", b"waits")],
    )
    .await?;
    found(store, s, By::Facts(vec![id(INDEX)]), &[(INDEX, b"index")]).await?;
    let ended = Gated::Ended(gated::ended(plan, Time(EXPIRES), Ending::Expired));
    let moved = vec![fact("gated act-1", b"expired", keyed(&ended))];
    let plane = vec![entry(at(1, 6), EXPIRES, author, "x1", b"x1")];
    judge::landed(
        &commit(store, step(s, era, at(1, 5), plane, moved)).await,
        at(1, 6),
    )?;
    found(store, s, gated_act(), &[("gated act-1", b"expired")]).await?;
    found(
        store,
        s,
        By::Party(Party::Seat(own.clone())),
        &[("gated act-1", b"expired")],
    )
    .await?;
    found(store, s, By::Due(Time(EXPIRES * 10)), &[]).await?;
    found(store, s, By::Facts(vec![id(INDEX)]), &[(INDEX, b"index")]).await?;
    Ok(())
}
