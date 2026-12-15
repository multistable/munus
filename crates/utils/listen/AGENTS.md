<!-- begin generated line -->
An HTTP listener that holds every caller to the bounds its user gives it.
<!-- end generated line -->
The crate `listen`, of the row `utils`: it imports nothing of the workspace, with hyper's HTTP/1.1 server, `hyper-util` and tokio. Each driving adapter that serves HTTP serves through it.

## Rules

- **It has no value of its own but the pause after a failed accept, and names no route, no status and no header of its user's:** each bound is given it (`Bounds`), and what answers a call is its user's (`Answers`), so that two servers of one process hold their callers each to its own. Held by `tests/listen/scripted.rs`, whose script answers by rules of its own.
- **A caller holds a connection no longer than its bounds:** a head or a body that does not come whole in its time is cut off with no answer, and past the bound on connections the next waits for a slot. Held by `tests/listen/bounds.rs`.
- **A body is read off before any answer, to twice its bound, a refused call's too,** so that its caller reads the answer and never a reset, which it could not tell from an answer lost. Held by `tests/listen/bodies.rs`.
- **A stop drops every connection before `run` returns; one to drain tells `Phases` first, serves on, then lets calls in flight end,** so that nothing it served outlives it and no call is cut. Held by `tests/listen/stops.rs`.

## Commands

```sh
cargo nextest run -p munus-listen     # every test, on 127.0.0.1
cargo test --doc -p munus-listen      # the examples
```

## Pointers

- [The row `utils`](../AGENTS.md)
- [The HTTP API](../../contexts/plane/api/api-http/AGENTS.md), its first user, whose bounds say why each is what it is
