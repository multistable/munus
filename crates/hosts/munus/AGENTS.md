<!-- begin generated line -->
The program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.
<!-- end generated line -->
A crate of the row `hosts`. It imports `cli` and what serves a start: the machine, `api-http`, `api-a2a`, `listen`, the two stores and the anchor, the OIDC adapter, tokio; in its tests `wire`, the client, the kit, rustls.

## Rules

- **`src/main.rs` calls `cli::main` with the process's arguments, its variables, `cli::SystemClock` and `serve::Composed`, and nothing else,** so that the program is the command tree and holds no rule of its own; `src/serve.rs` composes a server, deciding nothing.
- **Its tests hold the process, which the census does not:** the exit status, the streams, the readable form, colour off a terminal, a closed pipe (exit `1` and a note), a hostile line's time and size. Each case of `tests/munus/main.rs` keeps, in each form, snapshots of its streams and exit class (`.exit`) in `tests/munus/snapshots/`; `tests/munus/serve.rs` and `serve/` run the program as a server, keep its start lines, and hold the token of starts that race or are killed; `tests/munus/a2a.rs` reads tasks over A2A beside the API.
- **A snapshot is written again only on purpose,** with `SNAPSHOTS=overwrite`, after its change has been read; `verify` never writes one.
- **The kit's journeys run in process and through the program, two tiers of one line,** so that the wire, its JSON and the transport are judged too: `tests/munus/journeys.rs` says how. In process, `journeys/driver.rs` and `driver/paired.rs`: the machine over the store in memory behind `Faults`. Through a running munus, `driver/http.rs`: `munus serve` for each run, on disk only where the journey restarts, called through the client. The line, `snapshots/kit.line.txt` and `.json`, is held both ways with the floors read from `spec/`, and never written over a broken run: a known gap lands as an owed row or a kernel stop.

## Commands

```sh
cargo nextest run -p munus                       # the program's snapshots, streams and exit
SNAPSHOTS=overwrite cargo nextest run -p munus   # writes the snapshots again from the program, and the kit's line from its runs
cargo nextest run -p munus journeys              # the kit's journeys and its line, in both tiers
```

## Pointers

- [`../../cli/AGENTS.md`](../../cli/AGENTS.md), the contract and its census, and the kit's words
