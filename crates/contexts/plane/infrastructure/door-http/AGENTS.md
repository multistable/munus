<!-- begin generated line -->
The door's adapter over HTTP.
<!-- end generated line -->
The crate `door-http`, an adapter of the plane: it imports `door` and `egress`, and calls an address a user registered through `egress` alone, the one crate that may.

## Rules

- **A bell is a `POST` of its bytes with `content-type: application/json`, `content-digest` (RFC 9530, SHA-256) and, where the host names the workload's token's file, `authorization: Bearer <token>`, the file read again at every bell,** so that the door's host verifies the workload as it does today, and a rotated token is never stale. Held by `tests/door-http/rings.rs`.
- **Only an answer of status 200 is the door's; every other status, a redirect among them, and every call that `egress` refuses or that comes to no answer, is no reply,** as the stopgap for the bell's transport says (`docs/doors.md`). Held by `tests/door-http/rings.rs`.
- **A token's file that cannot be read, or holds none, rings nothing,** since a bell that the door's host cannot verify is refused there anyway; the host says it as `bell.refused`. Held by `tests/door-http/rings.rs`.
- **A bell is rung over `https`, the door's certificate checked against the adapter's `Trust` for its host, and in `http` only at an address the policy names, never a public one,** so that a bell's token never crosses a public network in clear; a server not trusted is refused, never rung. Held by `tests/door-http/secured.rs`.
- **A door's URL is admitted unless no bell can ever be rung there: a scheme other than `http` and `https`, a user, a host written as an address the policy refuses, or `http` at a public address,** a name being held to the policy at each bell. Held by `tests/door-http/rings.rs` and `tests/door-http/secured.rs`.

## Commands

```sh
cargo nextest run -p munus-door-http   # every test, against doors on 127.0.0.1
cargo test --doc -p munus-door-http    # the examples
```

## Pointers

- [The door's port](../../ports/door/AGENTS.md)
- [The guarded outbound call](../../../../utils/egress/AGENTS.md)
- [A door over HTTP](../../../../../docs/doors.md)
