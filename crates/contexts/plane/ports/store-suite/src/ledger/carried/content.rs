// SPDX-License-Identifier: Apache-2.0
//! The clause of the content kept apart with an entry, read back by the entry's place (§1.2).

use kernel::shape::ledger::{Bookmark, Space};
use store::{Contents, Era, Error, Ledger, Recorded};

use super::Clause;
use crate::calls::{commit, opened};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, space, step};
use crate::{Broken, Factory, Ran, judge};

/// The least number a store's integer does not hold, 2^63.
const PAST: u64 = 1 << 63;

/// Returns an entry at a place, by an author, under an id, with the content given.
fn said(place: Bookmark, by: &str, id: &str, content: &[u8]) -> Recorded {
    let mut one = entry(place, 1, &author(by), id, id.as_bytes());
    one.content = content.to_vec();
    one
}

/// Holds that the content kept apart with an entry reads back by the entry's place, byte for byte,
/// with the era and the head it was read at; that a place that holds no entry, an entry of another
/// generation, a refused step's or another space's, reads none; and that a place not below 2^63 is
/// refused as `too_large` (§1.2).
///
/// In the space `a`, a first step holds an entry of `p` under `one` with the content `first said`
/// and an entry of `q` under the same id with `second said`; a second step holds an entry with no
/// content; a third, on a head that has moved, holds one with `late` and is refused. In the space
/// `b`, a step holds an entry with `b said`. Then the three places of `a` read their own content,
/// the empty one empty; the fourth place of `a`, the refused step's, reads none, and so does the
/// first place at the second generation; the first place of `b` reads `b`'s content at `b`'s head.
/// The five places of `a` are then read in one read, in the order the reads above name them, the
/// first named again at the end: each reads what it read alone, the first twice. A read that names
/// no place reads the head alone. A place whose revision, or whose generation, is 2^63 is refused
/// as `too_large`, alone or after a place that holds content.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_content_kept_with_an_entry_reads_back_by_its_place<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TheContentKeptWithAnEntryReadsBackByItsPlace;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            let first = vec![
                said(at(1, 1), "p", "one", b"first said"),
                said(at(1, 2), "q", "one", b"second said"),
            ];
            judge::landed(
                &commit(&store, step(&a, era, EMPTY, first, Vec::new())).await,
                at(1, 2),
            )?;
            let second = vec![said(at(1, 3), "p", "two", b"")];
            judge::landed(
                &commit(&store, step(&a, era, at(1, 2), second, Vec::new())).await,
                at(1, 3),
            )?;
            let late = vec![said(at(1, 4), "p", "late", b"late")];
            judge::moved_head(
                &commit(&store, step(&a, era, at(1, 2), late, Vec::new())).await,
                at(1, 3),
            )?;
            let beside = vec![said(at(1, 1), "p", "one", b"b said")];
            judge::landed(
                &commit(&store, step(&b, era, EMPTY, beside, Vec::new())).await,
                at(1, 1),
            )?;

            let reads: [(&Space, Bookmark, Bookmark, Option<&[u8]>); 6] = [
                (&a, at(1, 1), at(1, 3), Some(b"first said")),
                (&a, at(1, 2), at(1, 3), Some(b"second said")),
                (&a, at(1, 3), at(1, 3), Some(b"")),
                (&a, at(1, 4), at(1, 3), None),
                (&a, at(2, 1), at(1, 3), None),
                (&b, at(1, 1), at(1, 1), Some(b"b said")),
            ];
            for (in_space, place, head, content) in reads {
                let what = format!(
                    "the content at {}:{} in `{}`",
                    place.generation.0, place.revision.0, in_space.0.0
                );
                let due = kept(era, head, &[content]);
                judge::equal(&what, &read(&store, in_space, &[place]).await?, &due)?;
            }
            let in_a = || reads.iter().filter(|(in_space, ..)| *in_space == &a);
            let mut places: Vec<Bookmark> = in_a().map(|(_, place, ..)| *place).collect();
            let mut said: Vec<Option<&[u8]>> = in_a().map(|(.., content)| *content).collect();
            places.push(at(1, 1));
            said.push(Some(b"first said"));
            let due = kept(era, at(1, 3), &said);
            let what = "the content at the places of `a`, in one read";
            judge::equal(what, &read(&store, &a, &places).await?, &due)?;
            let due = kept(era, at(1, 3), &[]);
            judge::equal("no place", &read(&store, &a, &[]).await?, &due)?;
            for past in [at(1, PAST), at(PAST, 1)] {
                for asked in [vec![past], vec![at(1, 1), past]] {
                    let answer = store.contents(&a, &asked).await;
                    judge::equal(
                        "the content at a place past 2^63",
                        &answer,
                        &Err(Error::TooLarge),
                    )?;
                }
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Returns what a read of content is due to give, the content at each place in order.
fn kept(era: Era, head: Bookmark, contents: &[Option<&[u8]>]) -> Contents {
    Contents {
        era,
        head,
        contents: (contents.iter())
            .map(|content| content.map(<[u8]>::to_vec))
            .collect(),
    }
}

/// Returns the content kept with the entry at each of some places, or what the store answered in
/// place of it.
async fn read<L: Ledger>(store: &L, space: &Space, at: &[Bookmark]) -> Result<Contents, String> {
    answered("contents", store.contents(space, at).await)
}
