Programs on other protocols' own libraries, which work with munus and know nothing of it.
A member outside the Rust workspace. Each example imports nothing of the workspace, and nothing imports it.

## Rules

- **An example knows nothing of munus:** it imports no module of the workspace and sends no header of munus's, so that what it shows works with any program of its protocol. Held by each example's suite, which reads its imports.
- **Each example is its own `uv` project, its dependencies pinned with `==` and locked,** so that a person who copies it gets what CI ran. Held by each suite, and by `uv run --locked`.
- **What a person types lives in `docs/`, and each example's suite runs the page's two sessions as written and matches each output they show,** against the program built from the change, on 127.0.0.1 at ports the system chooses, so that none of their commands and outputs drifts from what works. A session's block fenced other than `sh` or `json` is refused, and each session's count of outputs is pinned, so none is skipped. What `…` leaves out, and the page's outputs outside the sessions, no suite here holds. The stage `pytest` of `cargo xtask verify` runs it for a change under `examples/`, `crates/` or `docs/`, since the page runs the examples one after another.

## Commands

```sh
cargo xtask verify                              # from the root: each example's suite, with the built program
uv run --locked pytest -q                       # in an example: its suite; MUNUS_BIN names the program
```

## Pointers

- [The page both examples show](../docs/a2a.md), the client's session first and the agent's after it, from one folder against one server
