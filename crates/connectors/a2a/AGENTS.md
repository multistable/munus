<!-- begin generated line -->
The client of an A2A agent, as `munus front` calls the agent it fronts.
<!-- end generated line -->
The crate `a2a`, of the row `connectors`: the client of an A2A agent, which `munus front` calls the agent it fronts with. It imports `egress`, and `a2a-lf`'s types as the edge does (`deny.toml`).

## Rules

- **Every call goes through `egress`,** so that an agent's address is resolved, checked against the operator's policy, connected to as checked, never redirected, and capped. Held by `deny.toml`.
- **Its bindings are its own, its types `a2a-lf`'s:** JSON-RPC and HTTP+JSON, each written against the specification's text, every call with `A2A-Version: 1.0` and the agent's credential in the header its card names. Held by `tests/a2a/calls.rs`, on the raw bytes.
- **The interface called is the card's first in a binding it speaks at `1.0`, and a credential is presented only as HTTP's bearer or an API key in a header;** any other scheme is refused, named, before a call. Held by `tests/a2a/card.rs`.

## Commands

```sh
cargo nextest run -p munus-a2a   # every test, against agents on 127.0.0.1
```

## Pointers

- [The row `connectors`](../AGENTS.md)
- [`egress`](../../utils/egress/AGENTS.md), every call's way out
- [A2A's edge](../../contexts/plane/api/api-a2a/AGENTS.md), the same types from the other side
