<!-- begin generated line -->
The identity seam over OIDC, by each issuer's keys.
<!-- end generated line -->
The crate `identity-oidc`, an adapter of the plane: it imports `identity`, with `aws-lc-rs` for signatures, `base64`, `serde_json`, tokio, and `reqwest`, the one crate besides the object store's that reaches it (MAP-006), to read an issuer's keys.

## Rules

- **A token is taken in RS256 or ES256 alone,** read from its header before any key: `none`, HMAC and every other algorithm are refused, so a public key is never taken for a secret. Held by `tests/identity-oidc/checks.rs`.
- **Each check holds in one order, and a refusal names the first that fails** (`src/lib.rs`): form, algorithm, claims, issuer, key, signature, then audience and times, after the signature alone; then a platform's `org` and `run`; then a stated principal. `iss` and `aud` are matched exactly; `exp`, `nbf` and `iat` within `LEEWAY`, 30 s. Held by `tests/identity-oidc/checks.rs` and `src/token.rs`.
- **An issuer's keys are read from the address its settings pin, never the token's, never twice within `FLOOR`, and beside the calls, one read at a time** (`src/lib.rs` says when): a token whose key is held waits for none, and those that wait share one, so a key server that hangs holds up only them. Held by `tests/identity-oidc/keys.rs`.
- **A principal is `<prefix>:<sub>`, and an issuer's keys check its own tokens alone**, so two issuers never meet. Held by `tests/identity-oidc/checks.rs`.
- **A platform's token, its issuer named with an `org`, names that `org` and a kind that is its `sub`'s, and an agent's, and no other, asserts its `run`,** the attribute the guards count by; a workload's issuer asserts nothing ([the token](../../../../../docs/tokens.md)). Held by `tests/identity-oidc/platform.rs`.
- **No token is kept or said:** no refusal and no `Debug` holds a part of one. Held by `tests/identity-oidc/checks.rs`.
- **The clock is the host's to give,** so the tests move it and no test sleeps.

## Commands

```sh
cargo nextest run -p munus-identity-oidc   # every check and the key reads, against fixture issuers of both shapes on 127.0.0.1
```

## Pointers

- [The seam's port](../../ports/identity/AGENTS.md), and [the settings](../../../../../docs/settings.md) that name the issuers
