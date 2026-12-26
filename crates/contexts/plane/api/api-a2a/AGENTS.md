<!-- begin generated line -->
A2A 1.0 over a machine: an agent for each address, its card and its tasks, over both HTTP bindings.
<!-- end generated line -->
The crate `api-a2a`, of the plane's `api`: it imports `machine`, `wire` and `listen`, with A2A's own types (`a2a-lf`), hyper's, and `serde_json`; its tests a runtime of tokio's and `serde`.

## Rules

- **It translates and decides nothing:** it names no kernel type and no port, reaches a machine through `machine::Speak` alone, and keeps nothing between two calls, so that a rule of munus has one home and A2A adds none. A word of A2A's lives in this crate and in the connector `a2a`, the client of an A2A agent, and in no other. Held by the map (MAP-001), `deny.toml`, which lets A2A's types into these two crates alone, and `tests/api-a2a/callers.rs`.
- **Every call is taken in one order** (`src/call.rs`): its host in development, its path, for a card who may read one, the identity seam, the space, the seat its principal acts as; then its body, its version, its operation and what that names; then the machine. So a call with no credential learns nothing but that, not even its space. Held by `tests/api-a2a/callers.rs`.
- **What is refused before a call is read is refused as HTTP, on both bindings; an error of a JSON-RPC call that was read is in an answer of the status 200** (`src/binding/jsonrpc.rs`), since a client of A2A drops the error of any other status. The same error is written of both from one value, `Refused` (`src/refused.rs`). Held by `tests/api-a2a/bindings.rs`.
- **What its caller is not shown is answered as what does not exist,** the same bytes, and no answer repeats the id it was asked: another's task, a task at another agent, and a task whose message is no longer shown. Held by `tests/api-a2a/hidden.rs`.
- **Each of munus's positions, endings and reasons has a row, and a test over every one fails where one is added** (`src/task/state.rs`, `src/refused/kind.rs`): the wire's enums are open, so no `match` here could ask for it. What has no row is answered as a fault, never as a guess. Held by the tests of both files.
- **The page's tables are the edge's own** (`src/tables.rs`): its states, operations and errors in `docs/a2a.md` are written between their markers by the example `tables`, from the tables the edge decides by, `OPEN`, `ENDED`, `Operation::METHODS`, `PATHS` and `ROWS`, so that the page says what the code does. Held by the stage `gen` and the tests of `src/tables.rs`; `PATHS` is held to the router by `src/route.rs`'s.
- **A card says what the runtime said, and for the rest what the address gives** (`src/card.rs`), so that an address nobody described has the card of one nobody holds, and no card says who is there. Its tag is its bytes'. Held by `tests/api-a2a/cards.rs`.
- **A value that A2A's types would change is never sent through them, nor taken from a client** (`src/parts.rs`): they keep one content of a part that has two and drop a field they do not know, each in silence; such a value goes as data, whole, and a part a client sends that they would change is refused. Every value the edge writes, and each JSON example of A2A's specification, vendored with its protobuf file in `tests/a2a-v1.0.1`, is held to a whole trip through them by `tests/api-a2a/types.rs`, an example the crate does not carry by its mend beside it, and each key to a field the protobuf declares; a new version of `a2a-lf` is taken by it.
- **A message is munus's `send` under the message's own id, held until its task ends or asks, or the server stops holding it, at a drain's start or its caller's credential's end, when it answers the task as it stands** (`src/task/send.rs`), so that a retry is one act and finds one task; a send on a task may only join it, and a cancel's id is the caller's and the task's (`src/task/cancel.rs`). Held by `tests/api-a2a/sends.rs` and `cancels.rs`.
- **A caller's seat is taken only where the plane refuses an act `not_holder` and the seat shows nothing** (`src/task/seat.rs`), under an id of the principal, the seat and that act, since a take of a seat its principal attends fences its runtime; where it shows something, another act of the caller having taken it, the act is made again as it is, so that a new caller's acts in flight together each land; that take declares a role only where any start's would, and a caller refused one is told what declares it. Held by `tests/api-a2a/sends.rs` and the host's `a2a/sends.rs`.
- **A stream tells a task's status as `GetTask` writes it after each step that changed it, in order, once** (`src/task/stream.rs`): from what the task noted it read as and the revision of each message, never from the kernel's words, so every stream of a task tells the same. It ends at a terminal status, when its caller is no longer shown the task, at a drain's start, and when its caller's credential stops holding, as a held send stops holding then (`Caller::lasts`). Held by `tests/api-a2a/streams.rs` and the host's `a2a/streams.rs`.
- **A call held open takes a place in `listen`'s share of held calls, as the HTTP API's waits do, and one that finds none, or comes during a drain, is refused `busy` before anything is made** (`Serving::held`, `src/task/send.rs`): a send to be held now, and A2A's streams, each carrying its owned place for as long as it runs. So held calls never keep a card, a read or a cancel from its answer, and a drain is not asked again and again for what it answered at its start. Held by `tests/api-a2a/sends.rs` and `held.rs`.
- **A list is the caller's own** (`src/task/list.rs`): read as its seat, in `GetTask`'s order and words, its token a digest that finds a damaged or another's token and guards nothing, since each page is read with the caller's rights. Held by `tests/api-a2a/tasks/lists.rs`.
- **An extension is told only to a call that names its address, byte for byte, and shows nothing munus's own read wouldn't show the same caller** (`src/caller/extension.rs`): two, in preview, declared on every card, none required, their addresses made of one base, a break taking a new version and a withdrawal a release's warning, as the rule in `docs/a2a.md` says (the schemas under `docs/a2a/`, held by `cargo xtask gen`); a value is put on what the call read anyway, after the read's sight rule, and the answer echoes what it named only where it was answered. So a call that names none, or only addresses munus lacks, is answered as before, byte for byte. Held by `tests/api-a2a/tasks/extensions.rs`.
- **A principal with no seat is refused with no word of a setting,** and its host is told who it was (`Server::telling`), so that a stranger learns nothing of the settings and the operator learns which line to write. Held by `tests/api-a2a/callers.rs`.
- **The bounds are `BOUNDS`** (`src/server.rs`), which says why each is what it is: 64 connections, beside the 128 of the HTTP API in one process.
- **Its own tests run against a scripted `Speak` on the loopback address;** those on the real machine are the host's, in `crates/hosts/munus/tests/munus/a2a.rs` and `a2a/`, and A2A's official client reads, asks, answers and cancels through the built program in `sdk/python/tests/test_a2a.py`.

## Language

Owns:

- **edge**: this crate at work: A2A over one space of a machine.
- **agent**: an address of a space as A2A knows it: one URL, which takes messages and has a card.
- **binding**: one of A2A's two HTTP forms served here: JSON-RPC, and HTTP+JSON.
- **operation**: what A2A lets a client call, by its name in JSON-RPC, whichever binding carries it.
- **caller**: a principal, with the seat it acts as, which the host's settings give it.
- **extension**: A2A's word, owned here: what a call may name in `A2A-Extensions` to be told more than A2A's own fields hold, by an address under `https://w3id.org/munus/a2a/`; munus has two, `custody` and `send`, in preview.

A2A's own, as its specification defines them, and never munus's: context, artifact, part, history, role, status and state.

Reads from below: thread, message, task, answer, position, ending, detail, seat, read, seen, reason and card, all `wire`'s; `Speak` and failed, the machine's; identity and presented, the seam's; bound and stop, `listen`'s.

Never says: response, for an answer; skill, for what an address is let do.

## Commands

```sh
cargo nextest run -p munus-api-a2a   # cards, callers, sends, cancels, tasks, lists, extensions, bindings, what is hidden
cargo nextest run -p munus a2a       # the edge over the real machine, in the program
cargo test --doc -p munus-api-a2a    # every public item's example
cargo run -p munus-api-a2a --example tables   # the page's tables, or `cargo xtask gen`
```

## Pointers

- [`docs/a2a.md`](../../../../../docs/a2a.md), what a person reads to call an agent over A2A
- [`../../../../utils/listen/AGENTS.md`](../../../../utils/listen/AGENTS.md), the listener: the accept loop, the body, the stop
- [`../api-http/AGENTS.md`](../api-http/AGENTS.md), the HTTP API, which this one stands beside
- [`../../application/machine/AGENTS.md`](../../application/machine/AGENTS.md), the machine it asks through `Speak`
- [A2A 1.0's specification](https://a2a-protocol.org/latest/specification/)
