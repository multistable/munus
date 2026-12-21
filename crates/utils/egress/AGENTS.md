<!-- begin generated line -->
The outbound call to an address that a user registered, guarded against a forged address.
<!-- end generated line -->
The crate `egress`, of the row `utils`: it imports nothing of the workspace. Only `door-http` and the A2A connector depend on it (`deny.toml`), so no crate calls an address a user registered, or an agent an operator fronts, round it.

## Rules

- **An address that is not public is called only where the host's `Policy` names a range that holds it, a range naming the addresses it holds that are not public; a cloud's metadata service never, whatever the policy names, nor in NAT64's or 6to4's form; an IPv4 address inside IPv6, mapped, translated or compatible, is read as itself,** so that a user who registers a door cannot make the server call inside its own network or read an instance's credentials. Held by `tests/egress/policy.rs` and `tests/egress/refusals.rs`.
- **A host is resolved once for each call, and the connection is made to the address that was checked,** so that a name whose answer changes between the check and the connection (DNS rebinding) reaches nothing it was not allowed. Held by `tests/egress/answers.rs`.
- **A redirect is the call's answer, and its `Location` is never followed.** Held by `tests/egress/answers.rs`.
- **Every call is capped: the time to connect, TLS's handshake in it, the whole call by the time it is given, the size of the answer's body, and the calls at once,** so that no address registered can hold the server's time, memory or connections; a connection that falls quiet is probed. Held by `tests/egress/caps.rs` and `tests/egress/secured.rs`.
- **Only `http` is called, unless a caller secures the egress (`Egress::secured`): then `https` too, its server's certificate checked against the egress's `Trust`, and `http` only to an address its policy names, never a public one, whatever range holds it,** so that a public address is never called in plain by a secured caller, as the doors' and the A2A front's are; `refuses` says so of an address written in the URL; a URL that names a user or a password is refused. Held by `tests/egress/refusals.rs`, `tests/egress/policy.rs` and `tests/egress/secured.rs`.

## Commands

```sh
cargo nextest run -p munus-egress   # every test, against servers on 127.0.0.1
cargo test --doc -p munus-egress    # the examples
```

## Pointers

- [The row `utils`](../AGENTS.md)
- [The door's adapter over HTTP](../../contexts/plane/infrastructure/door-http/AGENTS.md), its one user
