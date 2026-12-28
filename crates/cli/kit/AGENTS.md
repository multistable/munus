<!-- begin generated line -->
The kit runs journeys of an agent fleet's use through a driver, under faults, and keeps the score.
<!-- end generated line -->
A crate of the row `cli`. It imports nothing of the workspace, and never a context; its words are the `### kit` block of `../AGENTS.md`.

## Rules

- **A journey is code over `Driver`, which speaks the kit's words and no type of the plane,** so that one journey runs in process, through a running program, or on an incumbent. A driver answers from what it reaches, never from what it was told: `tests/kit/expiry.rs`, `retry.rs`, `tell.rs` and `taken.rs` break a journey on one that remembers.
- **A fault that never falls leaves its run not built, never held,** and says what the journey read of the answered write (`journey::fell`).
- **`invariant::FIRST_RUNG` is the one list of what the first rung holds;** each invariant's citations are rows of §11 or headings of the specification. Held by `tests/kit/invariant.rs`.
- **An invariant's part is written beside its name wherever the line prints the name,** so that none in part reads as whole; the JSON gives each part once, in `in_part`. Held by `tests/kit/scoreboard.rs`.
- **A run through a running munus may come to not built only at a step of `scoreboard::DECLARED`, and for its reason,** so that a server that wrongly answers 501, or a driver that drops a fault, never passes as reach; the list only narrows. Held by `tests/kit/scoreboard.rs` and the host's scoreboard.
- **What was not counted is written `not yet counted`, never as a zero** (`scoreboard::NOT_YET_COUNTED`). Held by `tests/kit/scoreboard.rs`.
- **The first rung's slice of the vectors is one rule, `floor::first_rung`, over a step's inputs alone;** its part of a floor is counted by vector and by scenario. Held by `tests/kit/floor.rs`.
- **The scoreboard's two files are the `munus` host's,** which runs the journeys in process against the program's own crates and through the running program, and holds them both ways.

## Commands

```sh
cargo nextest run -p munus-kit                  # each journey on a driver in memory, the scoreboard, the invariants
cargo nextest run -p munus journeys             # the journeys in process, and the scoreboard against its two files
```

## Pointers

- [`../AGENTS.md`](../AGENTS.md), the kit's words
- [`../../hosts/munus/AGENTS.md`](../../hosts/munus/AGENTS.md), the driver in process and the scoreboard
- [The specification](../../../docs/spec/kernel.md), §11
