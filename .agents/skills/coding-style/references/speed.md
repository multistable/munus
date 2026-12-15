# Speed

How code is made fast here: by leaving work undone, by counting what a call
asks of the store, and by measuring before and after. No lint holds this
page. The reader of a change does, by what its pull request says of its cost.

## Leave work undone first

A better design beats faster code: read only what the question needs, and
never compute twice what does not change. Tune a line only once nothing can
be left out.

Read `reads` in `crates/contexts/plane/domain/kernel/src/admit/send/wake.rs`:
it names the sums that the guard on wakes reads only for a send that may owe
one.

## Count the trips to the store

A read of the store is a trip to a server where the store is Postgres. What a
call costs is mostly how many trips it makes, one after another, and hardly
ever the code between them. A loop that reads one fact for each item costs a
trip for each item.

- **In the kernel,** name every read that a decision will need in one round,
  with `round.read`, before the first `round.need`. Read `reads` in
  `crates/contexts/plane/domain/kernel/src/react/tasks.rs`. A decider has
  `ROUNDS` rounds, in
  `crates/contexts/plane/application/machine/src/converse.rs`, so a chain of
  reads that each wait for the one before also runs out.
- **Where a count grows with the data,** as with a task's messages, say what
  it is for 1, 10 and 100 of them. One that grows with each is a reason for a
  call that reads many at once. That call is the port's: load
  [`architecture`](../../architecture/SKILL.md).

## Measure, then change one thing

Guess at no cause. Run the case, find where its time goes, change that alone,
and run it again.

- Build with `--release`, on the store the claim is about, at several sizes.
- Give the middle and the slow end, p50 and p95, and how many runs they are of.
- On a busy machine time says little: compare counts, as reads, statements or
  allocations, or the processor's time, and say how busy the machine was.

A number the code rests on keeps its measurement beside it. Read the doc
comment of `AGAIN` in
`crates/contexts/plane/application/machine/src/converse.rs`: what was run, at
which values, and what each gave.

## Say what it cost and what it costs

A pull request that claims speed gives both, before and after, on inputs it
names, with the command that measured them. One that may slow a path says so
the same way. A claim with no number is taken out of the text.

## Bound what a caller sends before reading it

- **Its size,** before its bytes are kept: `BODY_BOUND` in
  `crates/wire/src/lib.rs`, and the bounds in
  `crates/contexts/plane/api/api-http/src/bounds.rs`, each with its reason.
- **Its depth,** by the reader that meets it first. `serde_json` refuses a
  text that nests past its limit. Never switch that limit off, and never give
  a thread a larger stack in its place.

## Maps and allocations

- **A map is a `BTreeMap`,** so that one input gives the same bytes on every
  run. A hash map is for a path that a profile names, and its fast hasher only
  for keys that the program makes: whoever picks the keys of such a map can
  make it slow, and a seat, an id or a role is picked by a caller.
- **An allocation is worth removing where a profile names it,** in a loop that
  runs for each item. Elsewhere the plain code stays.

## Where this comes from

- [The Rust Performance Book](https://nnethercote.github.io/perf-book/):
  profiling, hashing, allocations.
- [How uv got so fast](https://nesbitt.io/2025/12/26/how-uv-got-so-fast):
  what a design leaves undone, against the language it is written in.
- [The Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/guidelines/performance/index.html),
  on performance.
