# A2A 1.0.1, as the edge's tests read it

Vendored from [the A2A project](https://github.com/a2aproject/A2A), at its tag `v1.0.1` (`3303592588e388e62e0f69f701af531d2f4e3991`), under its licence, `LICENSE` beside them, Apache-2.0:

- `a2a.proto`, `specification/a2a.proto`, whole.
- `examples.json`, each JSON example of `docs/specification.md` whose type the edge's crate of A2A's types holds, and which the edge writes or may one day read: its place in that file, the type it is read as, the part of it that is of that type where it is a part, and its text as written. Where the crate does not carry it as written, `mended` is the value it does carry, and `why` says what the example lacks; the mends are munus's.

`tests/api-a2a/types.rs` reads each through the crate and holds each key the edge writes to the fields the protobuf declares.
