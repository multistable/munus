<!-- begin generated line -->
An HTTP listener that holds every caller to the bounds its user gives it.
<!-- end generated line -->
The crate `listen`, of the row `utils`: it imports nothing of the workspace, with hyper's HTTP/1.1 server, `hyper-util` and tokio. Each driving adapter that serves HTTP serves through it.

## Rules

- **It has no value of its own but the pause after a failed accept, the twice of a body's bound that it reads off, and the held calls' share and pause (`src/held.rs`), and names no route, no status and no header of its user's:** each bound is given it (`Bounds`), and what answers a call is its user's (`Answers`), so that two servers of one process hold their callers each to its own. Held by `tests/listen/scripted.rs`, whose script answers by rules of its own.
- **A caller sends no longer than its bounds:** a head or a body that does not come whole in its time is cut off with no answer, and past the bound on connections the next waits for a slot. Held by `tests/listen/bounds.rs`. No bound covers the reading of an answer: a caller that never reads its own holds its slot until a stop.
- **What answers a call reads its body first, whole (`whole`) or off (`read_off`), to twice its bound, a refused call's too,** so that its caller reads the answer and never a reset, which it could not tell from an answer lost. The listener reads none itself (`Answers`): an answer given with the body unread may reach its caller as that reset. Held by `tests/listen/bodies.rs`.
- **Held calls take one share of the connections, a place each (`Held`); one that finds none is refused at once, busy, after `PAUSE`,** so that they never hold out a call answered at once: the API's waits, A2A's held sends, its streams to come. Held by its examples and its users' tests.
- **A stop drops every connection before `run` returns, and leaves `Phases` at closing; one to drain tells it first, serves on, then lets calls in flight end,** so that nothing it served outlives it and no call is cut. Held by `tests/listen/stops.rs`.

## Commands

```sh
cargo nextest run -p munus-listen     # every test, on 127.0.0.1
cargo test --doc -p munus-listen      # the examples
```

## Pointers

- [The row `utils`](../AGENTS.md)
- [The HTTP API](../../contexts/plane/api/api-http/AGENTS.md), its first user, whose bounds say why each is what it is
