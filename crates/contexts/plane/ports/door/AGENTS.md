<!-- begin generated line -->
The door's port: what the plane asks of what rings a registration's door (§8.4).
<!-- end generated line -->
The crate `door`, a port of the plane: it imports nothing of the workspace, and no third-party crate.

## Rules

- **The port carries the door's URL, the bell's bytes and the time left, never a type of the wire,** so that what rings a door neither reads nor writes the published spelling: the machine spells the bell and reads the reply. Held by MAP-001.
- **A door's URL is held to what rings it before the door opens (`door::Door::admits`),** so that a door no bell can reach is refused `door_unreachable`, never charged as one that does not answer. Held by the machine's `tests/machine/courier/rung.rs`.
- **What rings a door answers the body of an answer of status 200, or why there is none (`door::Unrung`), and never rings again for the hand,** since a door that gives no reply leaves its hand to run out at its wait (§8.4, rules 2 and 8). Held by the machine's `tests/machine/courier/rung.rs`.

## Language

Owns:

- **ring**: what the plane does with a hand it recorded at a door: its bell, sent once, `door::Door::ring`.
- **unrung**: why a door gave no reply, `door::Unrung`.

Reads from below: door, bell, reply, hand, as the specification names them (§8.4).

## Commands

```sh
cargo test --doc -p munus-door   # the examples
```

## Pointers

- [The door's adapter over HTTP](../../infrastructure/door-http/AGENTS.md)
- [The machine](../../application/machine/AGENTS.md), which rings through the port
