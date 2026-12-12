<!-- begin generated line -->
The anchor as a file: the store port's anchor in one file outside what a backup restores, written whole.
<!-- end generated line -->
The crate `anchor-file`, an adapter of the plane with no supplier: it imports `store` and `kernel`, and reaches the file system through `std` alone.

## Rules

- **A change takes the lock on `<name>.lock`, reads the file as it stands, and writes it whole by `<name>.next`, flushed, renamed over it, then the folder flushed,** so a process's end leaves what stood or what was answered. Held by `src/write/tests.rs` and `src/kills.rs`.
- **`FileAnchor::new` alone makes the file, where nothing is; a missing file is never made again,** because a new anchor would hide a restore. Held by `tests/anchor-file/opened.rs`.
- **The rule is the port's alone,** `store::Anchored::advanced` and `store::Anchored::recorded`. Held by the storage suite's group `anchor`.
- **The file holds the port's form of an anchor, `store::kept::anchor`: records under `munus anchor`, format 1; another format is refused in words.** Held by the port's tests of that module and `tests/anchor-file/opened.rs`.

## Commands

```sh
cargo nextest run -p munus-anchor-file   # every test, the kills among them
cargo test --doc -p munus-anchor-file    # the examples
```

## Pointers

- [The store's port](../../ports/store/AGENTS.md) and [the storage suite](../../ports/store-suite/AGENTS.md)
- [What a store must give](../../../../../docs/store.md), its anchor
