<!-- begin generated line -->
The command tree that speaks the wire: its leaves, the reading of a line, the one renderer and the one writer.
<!-- end generated line -->
A crate of the row `cli`. It imports `wire` and `client` alone of the workspace; its words are the `### cli` block of `../AGENTS.md`.

## Rules

- **A leaf is a `Command` in `tree()`: its `wire::Leaf`, how its positional words resolve, how it runs, and the lines it states will refuse (`Command::refusing`),** so that the census reads every leaf from it.
- **A leaf runs on a thread of its own while a `Clock` waits for it,** so that a test reaches a limit without waiting: `SystemClock` in the program, a clock past its limit in the census.
- **`main` hands `serve`, `migrate` to the program's `serve::Server`, `backup` to `serve::Backing`, `front` to its `Front`; `run` serves nothing,** so that the census holds the start.
- **`run` is the outermost writer, and the only maker of `internal_error`.** A refusal is never an `Error`.
- **The example `words` and its test read the specification's table through `tests/cli/spec.rs`,** so that the two read it alike.
- **The census's validator, `jsonschema`, is a test's dependency alone, pinned exactly,** so that no program ships it.

What a new leaf keeps, each with [the census's check](tests/cli/census/checks.rs) or the test, in `tests/cli/`, that fails it:

- **One line of JSON and no progress:** `one line`; a stream it opens, OUT-001.
- **A refusal says what happened, its fix and who clears it:** `refusals`, `answers`.
- **Its exit is its code's class, and it lists each reason it gives:** `exit classes`, `refusals`.
- **A next action runs as written:** `next actions`, `next actions under another key`.
- **No output but `serve`'s start holds the data directory's token:** `token`.
- **Each name in its result has a text, which `describe` gives:** `src/describe/output/tests.rs`.
- **Its effect is one `wire` knows; a destructive leaf takes `--plan`, then `--apply` with the plan's digest:** `effect`.
- **A command a page, a README or a skill quotes is one the program reads:** `census/pages.rs`, `census/skills.rs`; one a fix names, a leaf: `sessions/guards.rs`.
- **Each check fails a leaf made wrong for it:** `planted.rs`.

## Commands

```sh
cargo test --doc -p munus-cli  # each public item's example
```
