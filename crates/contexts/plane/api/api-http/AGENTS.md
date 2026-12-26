<!-- begin generated line -->
The HTTP API of munus: the routes of its version 1 over a machine, who calls, the problem form
<!-- end generated line -->
The crate `api-http`, the plane's first of `api`: it imports `machine`, `wire` and `listen`, the HTTP listener it serves through, with hyper's types, tokio, `serde` and `serde_json`; its tests a runtime of tokio's.

## Rules

- **It adapts and never decides:** it names no kernel type and no port, and reaches a machine through `machine::Speak` alone; every answer is the machine's, written as the wire writes it, so that one rule has one home. Held by the map (MAP-001) and `tests/api-http/routes.rs`.
- **Every call is taken in one order:** its host in development, health, the identity seam, then its route, its method, its principal and its space (`src/call.rs`), so that a call naming another host, or that the seam refuses, learns nothing more, whatever it asks; the held clock's route asks no principal, as it is no one's act. Production takes any host and listener, its calls carrying tokens no page holds. Held by `tests/api-http/callers.rs`, `seam.rs` and `clock.rs`.
- **A call is let in by the seam the host chooses, `identity::Identity`, which `machine` gives it, and the principal it names is the one the machine is asked by** (`src/caller.rs`): a token refused is `token_refused`, 401, naming its check; keys unread `keys_unavailable`, 503; no answer holds a token. Held by `tests/api-http/seam.rs` and `callers.rs`.
- **Every answer of 400 to 599 that a route gives is the wire's `Problem`, its status its line's, from one table** (`src/refused.rs`): the plane's refusal 409, as is a check that refuses that its act words by a reason, and the machine's `chartered`, the one refusal it takes from its host's settings, `not_built` 501, `unavailable` and `busy` 503, the one status of `transient`, a fault `internal_error` 500 with no word of it, its words told to the host (`Server::telling`); so that a client reads each as the status says. A head hyper cannot read gets hyper's own 400, 431 or 414 before any route. Held by `tests/api-http/problems.rs`.
- **Nothing there is an answer:** a read that sees nothing is 200, `{"nothing":{}}`, and one of a thing its reader may not see is the same bytes, so that no answer says the thing exists. Held by `tests/api-http/routes.rs` and `crates/hosts/munus/tests/munus/routes/spoken.rs`.
- **The bounds are `Bounds`, one home** (`src/bounds.rs`), which says why each is what it is and hands `listen` its own: a body of the wire's `BODY_BOUND`, a head of 16 KiB and 32 headers, 10 s to send each, 10 s for an answer to wait to be read, 128 connections, 96 of them for waits, so that a caller holds a connection no longer than its bound; a slow body is cut off with no answer. Held by `tests/api-http/bounds.rs` and `crates/hosts/munus/tests/munus/routes/unread.rs`.
- **A body is read off before any answer, to twice its bound** (`crates/utils/listen/src/body.rs`), a refused call's too, so that the caller reads the answer and never a reset, which a client must call unsure. Held by `tests/api-http/bounds.rs` and `crates/hosts/munus/tests/munus/routes/drained.rs`.
- **A body in munus's own form is read strictly** (`src/known.rs`): the wire's reader first, then a walk that holds each object of munus's own form to the fields its published schema names, and refuses any other `malformed`, by its name; what is free, and a member a later version added, goes to the machine as it came. The schemas are read once, as the server is made. Held by `tests/api-http/known.rs` and `crates/hosts/munus/tests/munus/routes/known.rs`.
- **A wait holds at most the waits' share of the connections, is answered as it stands at a drain's start or its caller's token's end, and is let go when its caller leaves or the server stops** (`src/call.rs`, `src/wait.rs`): the share and its places are `listen`'s held calls (`listen::share`, `Held`), which A2A's held sends take theirs from too; past the share a wait is refused `busy` with `Retry-After`, so that waits never hold acts out; `seconds` is 60 where not given, 0 is answered at once, past 300 is `malformed`; one the plane refuses, as on a seat its waiter does not attend, is answered its refusal, 409. A wait on a seat that names any `until` is `malformed`, before a wait until a change is read. Held by `tests/api-http/waits.rs`, `seam.rs` and `crates/hosts/munus/tests/munus/routes/held.rs`.
- **The held clock answers a move once the courier's loop has reported a pass at the time moved to, and moves forward alone** (`src/clock.rs`), so that no earlier pass's report answers it and a move sent again is answered as the first; a move past the year 9999 is `malformed`, and one no pass answers within `Bounds::pass_time` is `unavailable`, so that no move leaves the store's time unheld or holds a connection; without one, `/v1/clock` is no route. Held by `tests/api-http/clock.rs` and `crates/hosts/munus/tests/munus/routes/held.rs`.
- **A stop drops every connection before `Server::run` returns; one to drain fails `/readyz` first and answers the waits it holds as they stand, serves on, refusing a new wait `busy` until the drain is over, then lets calls in flight end,** so that nothing it served outlives it and no call is cut. Held by `tests/api-http/stopped.rs`, `ready.rs` and `waits.rs`.
- **The operator's metrics, `GET /metrics`, are a page of six series in the text form collectors read, written from the machine's `metrics` and the host's count of dropped lines** (`src/metrics.rs`): let in by the seam as every call, given to the space's owner alone, `not_holder` to any other, and never written before the machine has given them; its one label is `reason`, so that no line names a space, seat, task or principal; it judges nothing, so that the page and `munus doctor` read one fact. Held by `tests/api-http/metrics.rs` and `crates/hosts/munus/tests/munus/serve/started/metrics.rs`.
- **Its own tests run against a scripted `Speak` on the loopback address;** those on the real machine and through the client are the host's, in `crates/hosts/munus/tests/munus/routes/`, as only a host imports all three.

## Language

Owns:

- **route**: a path of the API's version 1, with the one method it takes: a call on a space, the held clock, the metrics, or health.
- **caller**: who sends a call: the host it names, in development, and what it presents to the identity seam, its `authorization` and the principal it states.
- **bound**: a ceiling on what a caller sends or holds, a size, a time or a count, given in `Bounds`.
- **held clock**: in development, the clock the store reads, moved forward by `POST /v1/clock` alone.

Reads from below: act, signal, read, wait, receipt, seen, problem, refusal, reason and code, all `wire`'s; `Speak` and failed, the machine's; identity, presented and check, the seam's.

Never says: endpoint, for a route; response, for an answer; error, for a problem or a refusal.

## Commands

```sh
cargo nextest run -p munus-api-http   # the routes, who calls, the problems, the bounds, a body's fields, waits, the held clock, the metrics and a stop, over a scripted machine
cargo nextest run -p munus routes     # the routes over the machine in process, through the client
cargo test --doc -p munus-api-http    # every public item's example
```

## Pointers

- [`../../../../utils/listen/AGENTS.md`](../../../../utils/listen/AGENTS.md), the listener: the accept loop, the body, the stop
- [`../../../../wire/AGENTS.md`](../../../../wire/AGENTS.md), the shapes it reads and writes, and the problem form
- [`../../application/machine/AGENTS.md`](../../application/machine/AGENTS.md), the machine it asks through `Speak`
- [The specification](../../../../../docs/spec/kernel.md), §8.3
