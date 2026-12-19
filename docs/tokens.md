# A platform's token

Under `oidc`, a call is let in by a token that an issuer signed, carried as `authorization: Bearer <token>`. The plane checks it against the keys the issuer publishes and names its principal `<prefix>:<sub>` (the specification, §2 and §8.1, step 1). This page states the token a platform must mint for the plane, for the people, operators and runs it vouches for. It is munus's own, outside what the specification's conformance covers.

## The issuer

A server trusts a platform's issuer that [its settings](settings.md) name in `identity.issuers`, with the organisation its space is for:

```toml
[[identity.issuers]]
issuer = "https://platform.example"
jwks = "https://platform.example/keys"
audience = "munus-prod"
prefix = "pf"
org = "acme"
```

- `issuer` is the `iss` its tokens name, exactly.
- `jwks` is where its keys are read, pinned: never found from a token.
- `audience` is what a token for this server names in `aud`, one for each environment's space: `munus-dev` or `munus-prod`.
- `prefix` names its principals: its token for `operator:7` is the principal `pf:operator:7`.
- `org` is the organisation its tokens must name, the space's. It makes the issuer a platform's: its tokens are held to the rules below, and only its tokens assert a run.

A workload's issuer, such as a cluster's, is named with no `org`. Its tokens name their principal and assert nothing: a runtime that registers and pulls is known by its cluster's token. So a platform's issuer named with no `org` would hold its tokens to none of the checks of `org`, `principal_kind` and `run` below: `munus config check` warns of each issuer named with no `org`, and a start says each once in its log, `issuer.unchecked`, naming its prefix and those three. Neither changes what is admitted.

## The token

A JWS in its compact form. Its header names `alg` `ES256` (or `RS256`), and a `kid` that the issuer's keys hold. It names no `crit`. Its claims:

| Claim | What it holds | What the plane does with it |
|---|---|---|
| `iss` | the issuer's `iss` | finds the issuer, and the keys that check the signature |
| `aud` | the server's `audience`, a text or a list that names it | refuses another, `audience` |
| `sub` | the principal, `<kind>:<id>`: `user:<id>`, `operator:<id>` or `agent:<id>` | names the principal `<prefix>:<sub>` |
| `principal_kind` | its kind, `user`, `operator` or `agent`: the one `sub` is written under | refuses a token with none, another, or one that is not `sub`'s, `claims` |
| `org` | the organisation it acts in | refuses another, or none, `org` |
| `run` | the run an agent acts in: an agent's names one, and no other's does | asserts it for the call as the attribute `run`; refuses an agent's with none, or a person's or an operator's with one, `run` |
| `iat`, `exp`, `nbf` | whole seconds since the Unix epoch, `nbf` where it says | refuses a token past them by more than 30 seconds |

An `org`, a `principal_kind` or a `run` is a text that is not empty where it is given; one of another type is refused, `claims`. A refusal is `token_refused`, naming the check the token failed; it holds nothing of the token.

## A person's, an operator's and a run's

A person's token, for `user:u-1` in `acme`:

```json
{"iss": "https://platform.example", "aud": "munus-prod", "sub": "user:u-1", "principal_kind": "user",
 "org": "acme", "iat": 1800000000, "exp": 1800003600}
```

is the principal `pf:user:u-1`. An operator's names `operator:7` and `"principal_kind": "operator"`, and is `pf:operator:7`. A run's names the agent that acts in it, and the run:

```json
{"iss": "https://platform.example", "aud": "munus-prod", "sub": "agent:acme/desk/researcher",
 "principal_kind": "agent", "org": "acme", "run": "run-42", "iat": 1800000000, "exp": 1800003600}
```

is the principal `pf:agent:acme/desk/researcher`, with `run` asserted as `run-42`. Two runs of one agent are one principal, which eligibility, `distinct_from` and `revoke` compare. Where the space's charter names `run` as the attribute its guards count by (§6.7), its rate, burst and shares count each run apart. Since an agent's token must assert its run, no run is counted as its agent.

## Roles, checked when a token is minted

The plane reads no role from a token. It lets a principal act by its seats, its registrations and the charter; letting each act by a role is a line for the specification's next version. So a platform checks roles when it mints. It mints a token only for a principal whose roles allow every act the token lets it make:

| Token | Minted for | The acts it makes |
|---|---|---|
| a person's | a member of the organisation whose role allows each act below; a role that may only read gets none until reads are let by role | a person's: sends, answers and cancels, at the seats it takes |
| an operator's | an operator the platform enrols | the owner's, where the space's `owner` is its `pf:operator:<id>`: rules and the charter |
| a run's | a run the platform vouches is live, for the agent acting in it | its agent's, at the seats its runtime registered |
