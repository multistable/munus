<!-- begin generated line -->
The store's port: what the plane asks of a store, call by call in its groups, and the anchor kept outside what a backup restores.
<!-- end generated line -->
The crate `store`, a port of the plane: it imports `kernel` alone of the workspace, and no third-party crate.

## Rules

- **Every call is in one of five groups, each a trait of its own,** so that a crate is handed one group and no other. A step: `store::Ledger::read`, `store::Ledger::sum`, `store::Ledger::served`, `store::Ledger::begun`, `store::Ledger::worked`, `store::Ledger::counted`, `store::Ledger::turns`, `store::Ledger::contents`, `store::Ledger::time`, `store::Ledger::commit`. What takes no revision: `store::Beside::keep`, `store::Beside::keep_over`, `store::Beside::keep_each`, `store::Beside::pull`, `store::Beside::signal`, `store::Beside::count`, `store::Beside::keep_last_able`, `store::Beside::last_able`. The courier: `store::Courier::due`. Followers: `store::Followers::feed`, `store::Followers::save`, `store::Followers::cursor`. The operator: `store::Operator::backup`, `store::Operator::restore`, `store::Operator::export`, `store::Operator::import`, `store::Operator::backed`, `store::Operator::past`. Held by `tests/store/groups.rs`.
- **One call writes the ledger: `store::Ledger::commit`, which lands a step only if its era is the store's, the space's head has not moved, and each signal and turn it rests on is unchanged, and says which moved,** so that a step lands whole or not at all and the store orders two writers. Held by the storage suite, which every adapter runs.
- **No call holds a transaction open past its return:** no call gives back a handle, so that every backend meets the port in the same way. Held by the traits' signatures.
- **The port carries the bytes the plane writes and the kernel's keys, never a type of the wire,** so that the store neither reads nor writes the published spelling. Held by MAP-001.
- **A store has no expiry of its own: a fact ends only by an entry,** because an entry records everything the plane decided (§9, clause 10). Held by the storage suite.
- **Nothing in the anchor goes back:** `store::Anchor::advance` and `store::Anchor::record` refuse a value that is not after the one that stands, and write nothing, so that no restore brings an old generation back or makes an id twice; every anchor applies `store::Anchored::advanced` and `store::Anchored::recorded` and writes what they return, so the rule has one implementation. Held by `tests/store/rule.rs` and `tests/store/anchor.rs`.
- **What every store keeps alike and that names no database is `store::kept`:** the keys' forms, the index's rows and searches, a step's form in the port's order, an export's records, an anchor's form, so two stores keep a key one way, refuse in one order and read each other's export, and two anchors one form. Held by `src/kept/`'s tests.
- **A store says what it lacks,** through `store::Store::lacks`, so that the storage suite runs the groups that match. Held by `tests/store/capability.rs`.

## Language

Owns:

- **step**: what one commit writes, `store::Step`: the specification's step (§9, clauses 2 and 9), the entries of an act and of what fell due with it, with their facts, what each fact counts in, measures, what they serve to heads, the work under a hold, the turns, and index rows.
- **commit**: the one conditional write of a step, `store::Ledger::commit`; it answers `store::Commit`.
- **feed**: a space's entries after a cursor, in revision order, or the one answer that the cursor is too old, `store::Feed`.
- **era**: the store's count of restores and promotions of a replica, `store::Era`; a step of an older era is refused.
- **anchor**: the record kept outside what a backup restores, `store::Anchor`: the era, each space's generation, the last signed checkpoint, the counts of made ids and each space's highest revision issued.
- **capability**: a clause of the contract that a store may lack, `store::Capability`.
- **counts**: what a fact counts in, the kernel's `kernel::shape::ledger::Counts`, which the port re-exports: a group of a measure over live facts, the id it counts **once** there, so that two facts with one id count one, and **since**, when it began to count; a read of the group, `counted`, leaves out what the fact **without** counts in, the kernel's `Without`.

Reads from below: space, ledger, entry, revision, generation, bookmark, time, id, signal, refusal, seat, head, served, work, the holds begun at a region, party, region, author, measure, turn, pull, as the kernel's types name them; checkpoint, as §10 has it.

Never says: transaction, outside an adapter; expire, lease or reserve, for anything a store does by itself; fake; wire, but to say that the port names none of its types.

Synonyms to avoid: write or append, for commit; stream, changefeed or log, for feed; snapshot or dump, for backup; epoch or generation, for era (an epoch is the grammar's, a generation a space's); index, for a read's key, which is `store::By`.

## Commands

```sh
cargo nextest run -p munus-store                           # the anchor in memory, the groups, the codes and the capabilities
cargo test --doc -p munus-store                            # the examples
cargo clippy -p munus-store --all-targets -- -D warnings   # the workspace's lints
```

## Pointers

- [What a store must give](../../../../../docs/store.md), the contract as a reference page
- [The kernel specification](../../../../../docs/spec/kernel.md), §1.1 and §9
