<!-- begin generated line -->
The address of a Postgres database, read one way: its keys decoded, each given once, each one the store reads, and no password in it.
<!-- end generated line -->
The crate `postgres-address`, of the row `utils`: it imports nothing of the workspace, and `percent-encoding` alone. The settings' check and the store on Postgres both read an address through it, so that the two never read one address two ways.

## Rules

- **An address is read once, by `read`, whatever reads it:** a key decoded and in lower case, given twice, is refused, so that no reader takes the first `sslmode` and another the last. Held by `src/tests.rs`.
- **Only the keys the store reads are taken, and a password in any form is refused:** in the user's part, which the driver takes to the first `@` of what the store hands it, or as the key `password`; a refusal names no part where a password may stand. Held by `src/tests.rs`.
- **What a person reads of an address is `redacted`'s,** an address that reads as written, since it holds no credential then, unless its user's part is in doubt; any other with every credential replaced, and all but its scheme where its user's part cannot be told, by the twin of `munus-cli`'s rule for a URL (`bound/address.rs`): a change to one is a change to both. Held by `src/tests.rs`.

## Commands

```sh
cargo nextest run -p munus-postgres-address   # every reading and refusal
cargo test --doc -p munus-postgres-address    # the examples
```

## Pointers

- [The row `utils`](../AGENTS.md)
- [The store on Postgres](../../contexts/plane/infrastructure/store-postgres/AGENTS.md), and [the settings](../../../docs/settings.md)
