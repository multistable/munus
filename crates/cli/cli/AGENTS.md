<!-- begin generated line -->
The command tree that speaks the wire: its leaves, the reading of a line, the one renderer and the one writer.
<!-- end generated line -->
A crate of the row `cli`. It imports `wire` and `client` alone of the workspace; its words are the `### cli` block of `../AGENTS.md`.

## Rules

- **A leaf is a `Command` in `tree()`: its `wire::Leaf`, how its positional words resolve, how it runs, and a line it states will refuse for each reason it lists but `SHARED_REASONS` (`Command::refusing`),** so that the census reads every leaf from it. A leaf returns its outcome with its `args`, and never prints.
- **A leaf runs on a thread of its own while a `Clock` waits for it,** so that a test reaches a limit without waiting: `SystemClock` in the program, a clock past its limit in the census.
- **`main` hands `serve`, `migrate` to the program's `serve::Server`, `backup` to `serve::Backing`, `front` to its `Front`; `run` serves nothing,** so that the census holds the start.
- **`run` is the outermost writer, and the only maker of `internal_error`:** a fault of the program, an `Error`, prints that refusal with its retry and exits `1`, its own text in one note on standard error. A refusal is never an `Error`.
- **A server with no data directory keeps its token under its address in the state directory (`serve::Address`), kept or removed once its port is bound and before `server.ready`,** so that a start refused for its port never touches a live server's. Held by `found.rs` of the program's tests.
- **The bounds are `bound`'s, one home:** `WORDS`, 64 words; `ARGUMENT` and `ECHO`, 128 characters; `DIRECTORY`, 4,096; `REFUSAL`, 4,096 bytes.
- **The example `words` writes the generated files its own doc names, to `cargo xtask gen`'s contract (`--check` writes nothing; no `--base`); `tests/cli/spec.rs` reads the table for it and the test,** so that the two read it alike. Built outside the repository, its words test fails, naming where it looked.
- **The census's validator, `jsonschema`, is a test's dependency alone, pinned exactly,** so that no program ships it.

## Commands

```sh
cargo nextest run -p munus-cli                  # unit tests, the census, its planted leaves
cargo test --doc -p munus-cli                   # each public item's example
cargo run -p munus-cli --example words          # writes the generated files
cargo run -p munus-cli --example words -- --check   # names each stale one, writes nothing
```

## Pointers

- [`../AGENTS.md`](../AGENTS.md), the contract and the census
- [`tests/cli/census/checks.rs`](tests/cli/census/checks.rs), each check of the census
