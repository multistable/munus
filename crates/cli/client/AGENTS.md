<!-- begin generated line -->
The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time.
<!-- end generated line -->
A crate of the row `cli`. It imports `wire` alone of the workspace, and never a context; its words are the `### client` block of `../AGENTS.md`.

## Rules

- **The client speaks the wire alone and holds no rule of the plane,** so a server's answer is never its guess. A call is made as its caller states, else as the session's seat (`Client::made_as`).
- **An answer's status line alone says its shape** (`src/attempt.rs`): 200 the call's, 401 none, 400 to 599 a problem of that status, else not the shape; so a problem is never read as an answer. A receipt is an act's only with its id and digest.
- **Every attempt sends the same bytes; only no answer, a refused connection or `transient` is tried again** (`src/retries.rs`), so an act is retried under its id, a refusal never. A dropped wait asks for the seconds left. Refused connections in a row end a call at the time its caller states (`Client::refused_within`), else at its deadline, so that a runtime rides through a server's restart and a command tells soon that the server is gone; the first retry after one is told once (`Client::telling`).
- **An act is sure only of what an answer says of it, over every attempt** (§9, clause 3): the table of `src/lib.rs`, coded in `src/verdict.rs`, held by `tests/client/verdict.rs` and `receipts.rs`; so an act that may have landed is never called decided.
- **`act` takes an act never sent; one left unsure goes through `again`, in any process,** as the client keeps nothing to tell an id it was given (`Client::act`).
- **A retry names its server's URL and any principal stated, outlives the process and holds no token** (`src/retry.rs`), so only its author resends it; its `Debug` shows none of its message. Held by `tests/client/retry.rs`.
- **A call past the wire's `BODY_BOUND`, the server's own bound, is withheld,** so an act it would refuse is sure, never unsure from a reset. Held by `tests/client/bound.rs`.
- **Its tests run against a scripted server on the loopback** (`tests/client/scripted.rs`), with no machine.

## Commands

```sh
cargo nextest run -p munus-client     # each route, each class of failure, what a call is made as, the retries, the verdict on an act and its retry
cargo test --doc -p munus-client      # every public item's example
```

## Pointers

- [`../AGENTS.md`](../AGENTS.md), the client's words
- [`../../wire/AGENTS.md`](../../wire/AGENTS.md), the shapes it sends and reads
- [The specification](../../../docs/spec/kernel.md), §9
