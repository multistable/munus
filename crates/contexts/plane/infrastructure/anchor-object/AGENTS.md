<!-- begin generated line -->
The anchor as an object: the store port's anchor in one object of an object store.
<!-- end generated line -->
The crate `anchor-object`, an adapter of the plane: it imports `store` and `object_store`, the client of S3's protocol, which enters through it alone (MAP-006).

## Rules

- **A change reads the object and its ETag in one request, applies the port's rule, and writes it whole by an update on that ETag; a race lost is read and ruled again, 64 times at most,** so no writer overwrites another. Held by `src/change/tests.rs` and `tests/anchor-object/writers.rs`.
- **Every opening first makes the probe `<prefix>/anchor.probe` refuse a second create and a stale update, and never deletes it,** since a server that ignores a condition would let `new` overwrite. Held by `src/change/tests.rs` and `tests/anchor-object/opened.rs`.
- **`ObjectAnchor::new` alone makes the object, by a create; a missing object is never made again,** because a new anchor would hide a restore. Held by `src/change/tests.rs` and `opened.rs`.
- **The client's retries are off, so a failure of unknown outcome is `unavailable` and the caller reads again,** since a resent write would come back as a lost race. Held by review: `src/bucket.rs`.
- **Keys come from the settings alone, the secret printed nowhere; plain `http` only to the loopback address,** so a reply is never changed unseen. Held by `src/settings/tests.rs`.
- **The object holds the port's form of an anchor, `store::kept::anchor`, the bytes a file anchor writes.** Held by the port's tests of that module and `opened.rs`.

## Commands

```sh
cargo nextest run -p munus-anchor-object   # on your own server, named by MUNUS_TEST_OBJECT_STORE_URL
cargo xtask verify   # starts a throwaway versitygw
```

`MUNUS_TEST_OBJECT_STORE_URL` is the server's `http` address on the loopback address, its user part the key's id and secret joined by `:`, its path the bucket. The tests delete nothing: each writes under a prefix of the process's number and the time it began, so a server you name keeps what a run left, and no later run meets it.

## Pointers

- [The store's port](../../ports/store/AGENTS.md) and [the storage suite](../../ports/store-suite/AGENTS.md)
- [What a store must give](../../../../../docs/store.md), its anchor
