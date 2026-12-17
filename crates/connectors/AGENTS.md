<!-- begin generated line -->
The wire joined to one foreign system each, outside the server.
<!-- end generated line -->
The row `connectors`. Its crates may import `cli`, `wire` and `utils`, and never a context: each runs beside a server, as a client of it and of the system it joins.

## Rules

- **A crate here joins one foreign system to munus, and calls that system only through `egress`,** so that an address an operator names is resolved, checked and capped as a user's is. Held by `deny.toml`'s wrappers.

## Map

<!-- begin generated map -->
- [`a2a/`](a2a/AGENTS.md): the client of an A2A agent, as `munus front` calls the agent it fronts.
<!-- end generated map -->

## Language

### a2a

Owns:

- **agent**: an A2A agent this client calls, at the interface its card prefers, with its credential.
- **interface**: the URL and binding an agent is called at, the first of its card's in JSON-RPC or HTTP+JSON at `1.0`.
- **unfit**: said of a card this client cannot front, naming why: no interface it speaks, or a credential scheme it does not present.

Reads from below: egress, trust, policy, all `egress`'s; and card, message, task, part, A2A's own, through `a2a-lf`.

Translates at: the agent's answer, read as A2A's types, and never as a munus word.

Never says: endpoint, for an interface; token, for the agent's credential, which is the operator's secret for that agent alone.

## Pointers

- [The rows and what each may import](../map.toml)
