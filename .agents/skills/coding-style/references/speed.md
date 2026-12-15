# Speed

How code is made faster here, and what a change that moves its cost shows.
What a pull request owes is the review standard's, `docs/review.md`, under
"What every read answers": the cost, where it moves. No lint holds it; the
reader does.

## Leave work undone first

A better design beats faster code: read only what the question needs, and
compute nothing twice within one call. Tune a line only once nothing can be
left out. Nothing is kept between calls to save work: the root hub's ports
leave no global slot, and the machine reads every call at one head of its own.

Read `reads` in `crates/contexts/plane/domain/kernel/src/admit/send/wake.rs`:
it names the sums that the guard on wakes reads only for a send that may owe
one.

## Count the calls to the store

What a call costs is mostly how many calls it makes to the store, one after
another, where the store is Postgres; hardly ever the code between them. The
machine answers each question of a round with a call of its own
(`crates/contexts/plane/application/machine/src/converse.rs`, the loop over a
round's questions in `rounds`), so a decision that reads one fact for each
item makes a call for each item.

- **Where a count grows with the data,** as with a task's messages, say what
  it is for 1, 10 and 100 of them. One that grows with each is a reason for a
  call that reads many at once; such a call is the store's port's: load
  [`architecture`](../../architecture/SKILL.md).
- **Rounds are a bound of their own.** A decider has `ROUNDS` rounds
  (`converse.rs`), so a chain of reads that each wait for the one before can
  run out of them. The kernel's hub says how its deciders name their reads
  (`crates/contexts/plane/domain/kernel/AGENTS.md`, its rule on the two
  halves); `reads` in `crates/contexts/plane/domain/kernel/src/react/tasks.rs`
  does it.

## Measure, then change one thing

Guess at no cause. Run the case, find where its time goes, change that alone,
and run it again.

- Build with `--release`, on the store the claim is about, at several sizes.
- Give the middle and the slow end, p50 and p95, and how many runs they are of.
- On a busy machine time says little: compare counts, as calls, statements or
  allocations, or the processor's time, and say how busy the machine was.

A number the code rests on keeps its measurement beside it. Read the doc
comment of `AGAIN` in
`crates/contexts/plane/application/machine/src/converse.rs`: what was run, at
which values, and what each gave.

## Bound what a caller sends before reading it

- **Its size,** before its bytes are kept: `BODY_BOUND` in
  `crates/wire/src/lib.rs`, and the bounds in
  `crates/contexts/plane/api/api-http/src/bounds.rs`, each with its reason.
- **Its depth,** by the reader that meets it first: `serde_json` refuses a text
  that nests past its limit. No crate switches that limit off, or gives a
  thread a larger stack in its place, and a change that would is a change of
  the bound, with its reason.

## Maps and allocations

- **The tree's maps are `BTreeMap`s,** so that one input gives the same bytes
  on every run. A hash map is worth it on a path that a profile names, and its
  fast hasher only for keys the program makes: whoever picks the keys of such a
  map can make it slow, and a seat, an id or a role is picked by a caller.
- **An allocation is worth removing where a profile names it,** in a loop that
  runs for each item. Elsewhere the plain code stays.
