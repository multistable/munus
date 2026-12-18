<!-- begin generated line -->
The client of an A2A agent, as `munus front` calls the agent it fronts.
<!-- end generated line -->
The crate `a2a`, of the row `connectors`: the client of an A2A agent, and `munus front`'s runtime (`src/front/`). It imports `egress`, `cli`, `client`, `wire`, and `a2a-lf`'s types as the edge does.

## Rules

- **Every call goes through `egress`,** so that an agent's address is resolved, checked against the operator's policy, connected to as checked, never redirected, and capped. Held by `deny.toml`.
- **Its bindings are its own, its types `a2a-lf`'s:** JSON-RPC and HTTP+JSON, each written against the specification's text, every call with `A2A-Version: 1.0` and the agent's credential in the header its card names. Held by `tests/a2a/calls.rs`, on the raw bytes.
- **`munus front` calls the card's URL, once, and the interface it names, nothing else, each call checked again by `egress`; the agent's credential is read from its file at each call and goes nowhere else; it waits on munus, never reads it on a timer,** so that no sender names a place it calls and no secret leaves its owner ([the guide](../../../docs/a2a.md#an-a2a-agent-behind-an-address)). Held by `tests/a2a/front.rs` and `munus`'s `front` tests.
- **What an agent answers is one closed sum, read in `src/failed.rs` alone:** only an agent out of reach is called again, its work asked for once, whatever munus refuses. Held by `tests/a2a/answers.rs` and `munus`'s `front` tests.
- **The interface called is the card's first in a binding it speaks at `1.0`, and a credential is presented only as HTTP's bearer or an API key in a header;** any other scheme is refused, named, before a call. Held by `tests/a2a/card.rs`.
- **The address's card is the agent's, as read at start:** stated at munus before `front.ready`, so that a client reads the agent; a card munus refuses ends the start. Held by `src/front/stated.rs`, `tests/a2a/card.rs` and `munus`'s `front::started` tests.

## Commands

```sh
cargo nextest run -p munus-a2a   # its own tests
cargo nextest run -p munus --test munus -E 'test(/^front::/)'   # the built program
```

## Pointers

- [The row `connectors`](../AGENTS.md)
- [`egress`](../../utils/egress/AGENTS.md), every call's way out
- [A2A's edge](../../contexts/plane/api/api-a2a/AGENTS.md), the same types from the other side
