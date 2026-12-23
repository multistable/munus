<!-- begin generated line -->
The embedded store: the store's port kept in SQLite, the one crate that reaches it.
<!-- end generated line -->
The crate `store-embedded`, an adapter of the plane: it imports `store` and `kernel`, and SQLite's binding, which enters through it alone (MAP-006).

## Rules

- **In memory a store is one `memdb` database a keeper holds; on a file, `File::new` alone sets the write-ahead log,** as `memory` and `file` say. Held by `tests/store-embedded/`.
- **Every connection on a file has its journal, synchronisation and busy timeout read back exactly, or is refused,** because no kill shows a commit answered before its flush. Held by `src/file/tests.rs`.
- **Each handle is a connection; a store lacks failover, and in memory durability.** Held by the suite's groups and `src/kills.rs`.
- **A call runs at its first poll, on the caller's thread,** so a host calls it where it may block.
- **A commit holds its numbers below 2^63, then one `BEGIN IMMEDIATE` in the port's order that writes only a landing.** Held by the suite and `tests/store-embedded/calls.rs`.
- **A backup, restore, export or import is one transaction with all in memory twice at peak; only a restore removes entries;** a kill leaves it whole or undone. `backed` writes nothing. Held by the suite and `src/operator/tests.rs`.
- **A keep and a pull's keep are each one transaction; every other call beside the ledger is one statement.** Held by the suite and `src/courier/tests.rs`.
- **Every statement seeks, priced by fixed statistics (`schema::priced`), never `ANALYZE`,** so it costs what it finds. Held by `src/schema/priced/tests/plans.rs`.
- **A landed migration never changes and none after the third drops; a file at another version is refused,** because a file keeps what it made. Held by `src/schema.rs`.
- **Keys keep `store::kept`'s form; the time never goes back past the latest kept.** Held by their tests.

## Commands

```sh
cargo nextest run -p munus-store-embedded   # every test, the kills among them
MUNUS_STORE_KILLS=20000 cargo nextest run -p munus-store-embedded -E 'test(=kills::the_kill_harness_holds_on_a_file)'   # the long run, by hand
cargo test --doc -p munus-store-embedded    # the examples
```

## Pointers

- [The store's port](../../ports/store/AGENTS.md) and [the storage suite](../../ports/store-suite/AGENTS.md)
