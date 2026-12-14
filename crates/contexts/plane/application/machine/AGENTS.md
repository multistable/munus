<!-- begin generated line -->
The machine admits an act and makes a read through a store, deciding nothing.
<!-- end generated line -->
The crate `machine`, of the plane's `application`: it imports `kernel`, `store`, `identity`, `wire`, `serde_json`; its tests also the embedded store and the storage suite.

## Rules

- **The machine decides nothing:** what an entry, a fact and a fact's keys are is the kernel's, so that one rule has one home. The verdict it commits is the kernel's, and the step gives each fact the keys `kernel::ledger::keys::of` makes and no other (`src/admit/step.rs`); `machine::spell::fact` passes the keys it is given. Held by `tests/machine/journey.rs`, whose repeats are refused only while the keys the store counts by are the kernel's.
- **Every read of one conversation is made at one head, and at a time read before it:** the first read pins the head; a read at another, an advance of the anchor that another writer passed, or a commit that finds the head moved each decide again from the store's time, from an empty table, so that nothing rests on answers read at two heads, and no step is decided at a time older than its head; a commit refused as behind in time is such a step, since the store's time never runs back. A read may be decided at a time just before its head's last entry, where a writer lands between the two, and nothing commits on it. Held by `tests/machine/again.rs`, and the moved heads of `tests/machine/admit.rs`.
- **The store's era is the anchor's:** a first read at another era, the store having been restored, stops as not built, and so does an empty space the anchor holds no generation of, so that no step is decided on a ledger the anchor does not vouch for. The check holds while only a restore's own entry, not built, moves the anchor's era, so that a store restored without one reads at an era the anchor does not hold. Held by `tests/machine/again.rs`.
- **A question the machine has not built, the tasks in hand under a hold of more seats than one among them, is left unanswered, and a round of only such stops the act as not built, naming them;** so does a fact it does not spell, a verdict that carries a budget, a pass that closes a budget, a chain in a capacity named, a chain of two registrations of the principal that cover the seat, and a registration with two turns open at a seat. A stop writes nothing and makes no id. Held by `tests/machine/admit.rs`, `pulled.rs`, `courier.rs` and `held.rs`.
- **A courier's pass reads what has fallen due through the ledger, at the head it pins (`By::Due`), and commits what the kernel's `React` records as one step;** the store's list (`Courier::due`) only finds the spaces to pass, so that nothing is decided on a list read at no head. Held by `tests/machine/react.rs`.
- **A call of the courier's loop passes each space the due list names once, by its machine, telling a space's stop or failure beside the others' passes** (`courier::pass`), so that a stop in one space holds no other back. It reads on past each space it passed, so a stuck space never takes the others' turn. Held by `tests/machine/courier.rs`.
- **Only `courier::run` passes,** each space once a time round, then waits on the seam for a nudge, the next due time or `follow::EVERY`, so that when to pass is the machine's. Held by `tests/machine/courier/woken.rs`.
- **A space is as the machine makes it,** its lines and first generation (`src/machine/space.rs`), so that a host decides neither. Held by `tests/machine/setting.rs`.
- **A machine serves one space:** an act made in another is the machine's fault, before anything is read or written, so that no act lands in a ledger it was not made for. Held by `tests/machine/admit.rs`.
- **The anchor moves past each id a decision made, and past the step's last revision, before the commit,** so that an id is never made twice, whether or not a commit whose answer was lost landed. Held by `tests/machine/admit.rs`.
- **An answer given by construction holds only while no act the machine takes makes its state:** `Revoked` and `Offered` are `false`, `Door` none, and a cursor taken through none. An act that makes an offer stops at its spelling (`tests/machine/admit.rs`); no act of the kernel revokes a principal or opens a door.
- **`Shown` counts from a task's last redrive,** which starts its count again. Held by `tests/machine/journey/spoken/lived/aside.rs`.
- **A signal is decided, what the plane kept of it kept beside the ledger, and then what followed on its way committed as one step, with a pull's turn if any followed; it takes no revision** (§1.3): a pull's turn, a cursor's position and a heartbeat's time are each kept only over what was read, else decided again, so a pull made again counts nothing twice and two cursors or two heartbeats never move one back; a cursor behind the one kept leaves it and is answered it, and a heartbeat behind it is decided again; a heartbeat is kept only where no step moved its hold since it was read, else decided again, so one overtaken by its hold's end keeps nothing; a refused signal is not counted. Held by `tests/machine/pulled.rs`, `showing.rs`, `raced.rs` and `heartbeat.rs`.
- **A step rests on each turn, cursor and heartbeat its conversation read, by the bytes read,** so that a pull, a cursor or a heartbeat that lands between an act's or a pass's reads and its commit moves the step and it is decided again, and no write of a turn's own calls, and no renewal, is lost. Held by `tests/machine/raced.rs` and `heartbeat.rs`.
- **A refusal is counted under the act's author as the kernel names it (`Made::author`),** the seat a take takes where it is made as none, never under an author the machine chooses. Held by `tests/machine/admit.rs`.
- **A retry under an act's id is a read: it writes and counts nothing,** the kernel having found the act under its key (`Made::key`), so that a client whose answer was lost, or whose send raced its own, is told the one act. Held by `tests/machine/retry.rs`.
- **Its one refusal taken from its host's settings is `chartered`** (`Machine::chartering`, `src/admit.rs`): a `rule` of a role the settings declare, which the kernel admitted, is refused before the commit, writing and counting nothing, but under an id that begins `charter:`, which the wire takes from no client and the host's start makes. Why here: the settings are those roles' one writer while every server on the store runs them, and only where admission is sequenced does the refusal come after the id, so that a retry is still a read (§9, clause 3), and after the kernel's own refusals, so that a stranger is told `not_holder` and learns nothing of the charter (§8.1). Held by `tests/machine/setting/chartered.rs`.
- **A wait is a read held open through `Project` that writes and keeps nothing** (§1.3), woken by its follower at each step, each `follow::EVERY` and a second past its length, so it is never early nor an interval late; a stranger learns nothing. Held by `tests/machine/journey/wait.rs`.
- **A message's content goes only to a reader shown it at the grade of content,** so no stranger reads it. Held by `tests/machine/showing/content.rs`.
- **Only `src/speak.rs` and its folder speak the wire,** so no adapter names a kernel type. Held by `tests/machine/journey/spoken.rs`.
- **The machine answers an act only once the store answers its commit,** which a store does only once the step is durable (§8.1, step 6); a commit whose answer is lost is answered unsure.
- **An entry and a fact are written in a numbered spelling of the machine's own that names every field and every case of the kernel's type, with no `..`,** so that a field the kernel gains stops the build until the spelling says what becomes of it, and is never dropped in silence. Held by the build and by `tests/machine/spell.rs`, read back by kind and case.
- **One value has one spelling, which never changes under its number,** so that the bytes a store holds read back the same in every build. Held by `tests/machine/spell.rs` against each `spell/spelling-<n>.txt`.
- **A fact of a kind the machine does not spell is refused by its kind,** so that whoever spells one stops as not built and writes nothing. Held by `tests/machine/spell.rs`.

## Language

Owns:

- **spelling**: the machine's own way of writing an entry or a fact as the bytes a store holds, numbered `machine::spell::SPELLING`; never the wire's, which is published.
- **spelled**: of a fact's kind, that the machine writes it: a role, a hold, a message and a task.
- **setting**: the space a machine serves, as a value given at its making: its name, its owner and the lines that stand.
- **standing**: of a line of §6.7, that it holds in the space; a line that does not stand is not named.
- **conversation**: the rounds of one decider over the store's reads at one head (`converse`), from an empty table; the kernel's word is a round.
- **admission**: what the machine answers an act it took to its end (`Admission`), landed, retried or refused; apart from the kernel's outcome `admitted`, which a refused act has not.
- **pass**: what the machine answers a courier's pass it took to its end (`Pass`): quiet, where nothing had fallen due, or landed.
- **passes**: what one call of the courier's loop came to (`courier::Passes`): each space's pass, and where it stopped short of the list.
- **failed**: of an act or a read, that the machine took it to no answer (`Failed`): not built, a fault, the store's error, or unsure where a commit's answer was lost.
- **nudge**: a landed step's word, through the host's seam, to its space's follower and the courier's loop (`follow::Nudge`); never the text's `wake`.

Reads from below: entry, fact, id, keys, verdict, reacted, heard, question, head, era, anchor, step, turn, pull, cursor, feed, heartbeat, as the kernel and the store's port name them.

## Commands

```sh
cargo nextest run -p munus-machine  # the crate's tests
cargo clippy -p munus-machine --all-targets -- -D warnings  # the workspace's lints
```

## Pointers

- [The kernel specification](../../../../../docs/spec/kernel.md), §1.1, §1.2, §8.1 and §8.3
