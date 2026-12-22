<!-- begin generated line -->
The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time.
<!-- end generated line -->
A crate of the row `cli`. It imports `wire` alone of the workspace, and never a context; its words are the `### client` block of `../AGENTS.md`.

## Rules

- **The client speaks the wire alone and holds no rule of the plane,** so an answer is never its guess. A call is made as its caller states, else as the session's seat (`Client::made_as`).
- **An answer's status line alone says its shape** (`src/attempt.rs`): 200 the call's, 401 none, 400 to 599 a problem of that status, else not the shape; so a problem is never read as an answer. A receipt is an act's only with its id and digest.
- **Every attempt sends the same bytes; only no connection, no answer or `transient` is tried again** (`src/retries.rs`), so an act is retried by its id, a refusal never. A dropped wait asks the seconds left.
- **An act is sure only of what an answer says of it, over every attempt** (§9, clause 3): `src/lib.rs`'s table, coded in `src/verdict.rs`, held by `tests/client/verdict.rs`, `receipts.rs`, so one that may have landed is never decided.
- **`act` takes an act never sent; one left unsure goes through `again`, in any process,** as the client keeps no id it was given (`Client::act`).
- **A retry names its server's URL and any principal stated, outlives the process and holds no token** (`src/retry.rs`), so only its author resends it; its `Debug` shows none of its message. Held by `tests/client/retry.rs`.
- **A token goes over `https`, or plain HTTP to a private address** (`src/private.rs`, `src/tls.rs`), held by `tests/client/connect.rs`, `secured.rs`.
- **A call past `BODY_BOUND` is withheld,** so an act it would refuse is sure. Held by `tests/client/bound.rs`.
- **Its tests run against a scripted server on the loopback** (`tests/client/scripted.rs`).
- **A failure type is `#[non_exhaustive]`, and a match on one elsewhere names every member and ends in a wildcard arm standing alone,** with `#[expect(clippy::match_same_arms, …)]` where it repeats an arm: a wildcard merged into another arm is not seen by `wildcard_enum_match_arm`, the denied lint that names each match when the client adds a member. Add the member to each match it names.

## Commands

```sh
cargo nextest run -p munus-client     # every route, failure, retry and verdict, over HTTP and TLS
cargo test --doc -p munus-client      # every public item's example
```

## Pointers

- [`../AGENTS.md`](../AGENTS.md), the client's words
- [`../../wire/AGENTS.md`](../../wire/AGENTS.md), the shapes it sends and reads
- [The specification](../../../docs/spec/kernel.md), §9
