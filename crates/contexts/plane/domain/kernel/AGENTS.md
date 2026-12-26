<!-- begin generated line -->
The kernel: the specification's nouns, and how the kernel is asked and what it asks back.
<!-- end generated line -->
The crate `kernel`, the plane's domain: what every other crate of the plane stands on.

## Rules

- **No dependency at all, in its tests either,** so that the kernel is the same wherever it runs. Held by MAP-004.
- **No `std`: the crate builds for `wasm32v1-none`,** with `core` and `alloc` alone, so that nothing reaches a machine through it. Held by the stage `wasm32v1-none` of `verify`; `rust-toolchain.toml` names the target, which that stage and `cargo xtask doctor` hold (PIN-001).
- **No clock, no randomness, nothing asynchronous:** the time is a value in each call, and the kernel keeps nothing between calls, so that given every answer it decides at once, the same each time.
- **A word enters the specification first:** each word of its table of words (§12) has exactly one row in `WORDS` of `src/shape/mod.rs`, which names its type, and no row of `WORDS` names a word the table lacks. Held by `src/shape/tests.rs`, which reads the table from `docs/spec/kernel.md` with the repository's one reader of it, `cli`'s.
- **A position is a case of a closed sum that carries only its own fields, and a transition takes the case it leaves by value and names every field of it,** so that a field added later stops the build until each transition says what becomes of it. Held by `clippy::rest_pattern_accessible_field`, denied in `src/lib.rs`.
- **A position is read by a `match` that names every case, so that a case added later stops the build.** Held by `wildcard_enum_match_arm` and SUM-001, which refuses `if let … else`, `let … else` and `matches!` on the sums of positions.
- **Every decider is written in two halves, the reads it needs and then its checks, over a typed table of answers with one map for each kind of question** (`src/shape/ask.rs`), so that it names every read it can at once; a check it meets and has not built stops it as not built (§13), never passing. Each act's test holds each round's questions, so that a read left out of the first half is seen (`tests/kernel/form.rs`), and each check not built (`tests/kernel/send.rs`).
- **What applies a verdict or a signal asks nothing and computes nothing,** so that a replay applies outcomes and never decides again (§9, clause 10): a verdict carries each new value and each append, a refused act's only what fell due on its way, and a signal takes no revision (§9, clause 7). Held by the signature of `ledger::apply`, each act's test of its refusals, and `tests/kernel/ledger/`.
- **An act records first what has fallen due on the facts it names, its own chain among them, and reads every other fact as it stands; a signal and a read bring nothing up to date,** so that what falls due with no act stays the courier's (§8.1, step 4; §8.2). Held by `tests/kernel/time/acts.rs`.
- **An admitted act that names a hold as its capacity or its custody is work under it, a time its verdict keeps beside the ledger and no fact,** so that a lease that work breaks counts its silence from it: the verdict states the hold's whole next due time, and its step is the hold's last move (§3.2). Held by `tests/kernel/seats/work.rs` and `tests/kernel/saying/work.rs`.
- **An offer moves nothing until it is taken:** an `assign` of a seat keeps an offer, a fact no entry names, which a take reads where the role's `eligible` names whom its declarer or the owner offers (§3.3, rule 1). Held by `tests/kernel/seats/offer.rs`.
- **An act's seat and capacity are looked up as it names them, never searched for,** so that an act has one author (§2): `src/parties/` reads both in the one answer of the chain of holds. Held by `tests/kernel/parties.rs` and `tests/kernel/bind.rs`.
- **A message about a task joins it by the task's two seats, never by principal, and opens no task,** so that what is owed is one record (§4.3, P12). Held by `tests/kernel/saying/joined.rs` and `tests/kernel/saying/walk.rs`.
- **One principal holds, or has held to its end, one copy of what was said at a seat, however its take lands,** so that a line and P1 count principals (§4.7). Held by `tests/kernel/saying/acts/copies.rs`.
- **A copy under a line is owed to the plane: every ending passes `admit::task::closing`, which serves a copy's to its set's tally and never to its sender, and closes the set once,** so that its sender is told one ending (§4.7, P6). Held by `tests/kernel/saying/acts/sets.rs` and its walk.
- **An ask opens its set and no task, and an answer of it is made under a member's seat, counts once for each principal, its latest replacing its earlier one until the close, and leaves no message,** so that an ask's line counts principals and its table of entries holds (§4.7). Held by `tests/kernel/send/ask.rs` and `tests/kernel/send/ask/`.
- **A send to a selection is applied as exactly its list: each address meets each check on its own, in the order stated, and the first that refuses refuses it whole,** so that no part of a selection is sent (§4.7, §6.7). Held by `tests/kernel/send/selection.rs`.
- **A role is declared in one place, `seats::declare`, by a `rule` and a register that declares its own alike, and never under the name of the scope's built-in role, `owner`,** so that no principal takes the owner's seat and reads what is served to it (§3.2, §6.1). Held by `tests/kernel/rule/built_in.rs`.
- **Whether two regions overlap is one function, `seats::region::overlaps`,** so that the kernel, the store's index by overlap of regions and every adapter agree on which holds meet. Held by its table of known answers and its laws in `tests/kernel/seats/`.
- **A clause lives in the folder named for the section that states it, a decider in its part of §8's,** and `src/shape/` holds the nouns alone, each citing its section; `shape` imports no other folder, nor a section's folder a decider's, and no module names an ancestor of its own (a `use` never ends at `crate` or `super`); `src/lib.rs` declares the folders and nothing else. Held by MAP-009.

## Map

<!-- begin generated map -->
- [`src/acts/`](src/acts/AGENTS.md): the acts as their authors make them (§7): who acts, as which seat, and what each states.
- [`src/admit/`](src/admit/AGENTS.md): admission (§8.1): an act's checks in the specification's order, and its verdict.
- [`src/doors/`](src/doors/AGENTS.md): the door (§8.4): the deciders of what comes to the plane from a registration's door.
- [`src/ledger/`](src/ledger/AGENTS.md): state (§1): the fold of a space's verdicts and signals, and how a measure and a budget move.
- [`src/parties/`](src/parties/AGENTS.md): who acts (§2): the seat an act is made as, the capacity it names, and the chain of holds.
- [`src/project/`](src/project/AGENTS.md): projection (§8.3): what a reader sees of a thing, as of one revision.
- [`src/react/`](src/react/AGENTS.md): react (§8.2): the courier, the plane's one actor in time, as one pass over a space at a time.
- [`src/rules/`](src/rules/AGENTS.md): rules (§6): the default guards a send meets (§6.7), and a rule that gates one (§5).
- [`src/saying/`](src/saying/AGENTS.md): saying and owing (§4): what a send opens, custody, the endings, and what a task reads as.
- [`src/seats/`](src/seats/AGENTS.md): seats and holds (§3): a role, the regions of seats, a take, an offer of a seat, a hold's end.
- [`src/shape/`](src/shape/AGENTS.md): the nouns: one type for each word of the specification, and the form the kernel is asked in.
- [`src/time/`](src/time/AGENTS.md): waiting, and time (§5): a gated act, its pass and its expiry, and how a fact ends by the clock.
<!-- end generated map -->

## Language

Its words are the specification's: §12 and each section define them, and the kernel translates none. Beside them, it owns:

- **decider**: a pure function of what happened, the time and the answers known so far, which returns its output or the questions it lacks.
- **question**: what a decider asks of the store, the seams or its caller, one of a closed sum of kinds.
- **round**: one call of a decider, and the questions it names.
- **verdict**: what a decider of an act returns: what fell due on the way, and the act's entry or its refusal; for a retry under the act's id, the act as recorded, appending nothing.
- **heard**: what a decider of a signal returns: what the plane kept of the signal, or its refusal, and what followed on its way.
- **reacted**: what the decider of the courier's pass returns: the plane's entries of what fell due, in §8.2's order, and what they moved.

## Commands

```sh
cargo nextest run -p munus-kernel                             # the words, the form and the rounds
cargo build -p munus-kernel --lib --target wasm32v1-none      # the build with no `std`, as `verify` runs it
cargo clippy -p munus-kernel --all-targets -- -D warnings     # the workspace's lints and the kernel's own
```

## Pointers

- [The kernel specification](../../../../../docs/spec/kernel.md), §12 for the words
