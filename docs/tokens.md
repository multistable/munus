# An issuer's token

Under `oidc`, a call is let in by a token that an issuer signed, carried as `authorization: Bearer <token>`. The plane checks it against the keys the issuer publishes and names its principal `<prefix>:<sub>` (the specification, §2 and §8.1, step 1). This page states what such a token must hold, for an issuer that mints tokens for people, operators and runs. It is munus's own, outside what the specification's conformance covers. Its example is core-services, whose `iss` is `reveal-platform`.

## The issuer

A server trusts an issuer that [its settings](settings.md) name in `identity.issuers`:

```toml
[[identity.issuers]]
issuer = "reveal-platform"
jwks = "https://platform.example/auth/jwks.json"
audience = "munus-prod"
prefix = "cs"
org = "acme"
```

- `issuer` is the `iss` its tokens name, exactly.
- `jwks` is where its keys are read, pinned: never found from a token.
- `audience` is what a token for this server names in `aud`, one for each environment's space: `munus-dev` or `munus-prod`.
- `prefix` names its principals: core-services' token for `operator:7` is the principal `cs:operator:7`.
- `org` is the organisation its tokens must name, the space's. An issuer that mints for several organisations must be given one, or a token of any of them is let in.

## The token

A JWS in its compact form. Its header names `alg` `ES256` (or `RS256`), and a `kid` that the issuer's keys hold; core-services' is the key's RFC 7638 thumbprint. It names no `crit`. Its claims:

| Claim | What it holds | What the plane does with it |
|---|---|---|
| `iss` | the issuer's `iss` | finds the issuer, and the keys that check the signature |
| `aud` | the server's `audience`, a text or a list that names it | refuses another, `audience` |
| `sub` | the principal, `<kind>:<id>`: `user:<id>`, `operator:<id>` or `agent:<id>` | names the principal `<prefix>:<sub>` |
| `principal_kind` | `user`, `operator` or `agent` | holds an `agent`'s to asserting its run |
| `org` | the organisation it acts in | refuses another, or none, where the issuer's `org` is set: `org` |
| `run` | the run an agent acts in; a person's and an operator's carry none | asserts it for the call as the attribute `run` |
| `iat`, `exp`, `nbf` | whole seconds since the Unix epoch, `nbf` where it says | refuses a token past them by more than 30 seconds |

An `org`, a `principal_kind` or a `run` is a text that is not empty where it is given; one of another type is refused, `claims`. A refusal is `token_refused`, naming the check the token failed; it holds nothing of the token.

## A person's, an operator's and a run's

core-services mints three tokens, each for an hour at most. A person's, for `user:u-1` in `acme`:

```json
{"iss": "reveal-platform", "aud": "munus-prod", "sub": "user:u-1", "principal_kind": "user",
 "org": "acme", "iat": 1800000000, "exp": 1800003600}
```

is the principal `cs:user:u-1`. An operator's names `operator:7` and `"principal_kind": "operator"`, and is `cs:operator:7`. A run's names the agent that acts in it, and the run:

```json
{"iss": "reveal-platform", "aud": "munus-prod", "sub": "agent:acme/desk/researcher",
 "principal_kind": "agent", "org": "acme", "run": "run-42", "iat": 1800000000, "exp": 1800003600}
```

is the principal `cs:agent:acme/desk/researcher`, with `run` asserted as `run-42`. Two runs of one agent are one principal, which eligibility, `distinct_from` and `revoke` compare. Where the space's charter names `run` as the attribute its guards count by (§6.7), its rate, burst and shares count each run apart. An agent's token that asserts no run is refused, `run`, so that no run is counted as its agent.

## Roles, checked when a token is minted

The plane reads no role from a token. It lets a principal act by its seats, its registrations and the charter; letting each act by a role is a line for the specification's next version. So an issuer checks roles when it mints. It mints a token only for a principal whose roles allow every act the token lets it make:

| Token | Minted for | The acts it makes |
|---|---|---|
| a person's | a member of the organisation whose role allows sending, in core-services an administrator; a role that may only read gets none until reads are let by role | a person's: sends, answers and cancels, at the seats it takes |
| an operator's | an enrolled operator | the owner's, where the space's `owner` is its `cs:operator:<id>`: rules and the charter |
| a run's | a run the issuer finds live: registered, open, its agent active, asked for by the host that drives it, and every run it descends from live | its agent's, at the seats its runtime registered |

A runtime that registers and pulls is a workload, known by its cluster's token, a second issuer with no `org`.
