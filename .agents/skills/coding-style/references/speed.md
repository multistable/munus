# Speed

How code is made faster here, and what a change that moves its cost shows.
What a pull request owes is the review standard's, `docs/review.md`, under
"What every read answers": the cost, where it moves. No lint holds it; the
reader does.

## Leave work undone first

A better design beats faster code: read only what the question needs, and
compute nothing twice within one call. Tune a line only once nothing can be
left out. A crate that does hold something from one call for the next says in
its module what it holds, when it fetches it again and what bounds that: read
the module comment of
`crates/contexts/plane/infrastructure/identity-oidc/src/lib.rs`.

Read `reads` in `crates/contexts/plane/domain/kernel/src/admit/send/wake.rs`:
it names the sums that the guard on wakes reads only for a send that may owe
one.

## Count the calls to the store

What a call costs is mostly how many calls it makes to the store, one after
another, where the store is Postgres; hardly ever the code between them. A
decider asks the machine its questions in rounds (`rounds` in
`crates/contexts/plane/application/machine/src/converse.rs`), and `answer.rs`
beside it shows how each kind of question is met: most by reading the store,
some from what the machine has in hand. So a decision that asks once for each
item can cost a read for each item.

- **Where a count grows with the data,** as with a task's messages, say what
  it is for 1, 10 and 100 of them. One that grows with each is a reason to
  read many in one call; which reads the store offers is its port's to say:
  `crates/contexts/plane/ports/store/AGENTS.md`.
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

For a number the code rests on, the doc comment of `AGAIN` in
`crates/contexts/plane/application/machine/src/converse.rs` shows one way to
leave the run that chose it beside it: what was run, at which values, and what
each gave.

## Bound what a caller sends before reading it

- **Its size,** before its bytes are kept: `BODY_BOUND` in
  `crates/wire/src/lib.rs`, and the bounds in
  `crates/contexts/plane/api/api-http/src/bounds.rs`, each with its reason.
- **Its depth,** by the reader that meets it first: `serde_json` refuses a text
  that nests past its limit. No crate switches that limit off, or gives a
  thread a larger stack in its place, and a change that would is a change of
  the bound, with its reason.
