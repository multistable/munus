# Settings

Settings say how `munus serve` runs: its mode, where it listens, what it serves and where it keeps it. What a space holds is its charter, never a setting. This page is written from the settings' own table by `cargo xtask gen`, as is the settings file's schema, `crates/cli/cli/schemas/settings.v1.json`: edit the table, never the page.

A start reads each setting in layers, each over the one before:

1. its default;
2. its mode's own, where production's differs;
3. the TOML file that `--config` names;
4. its variable;
5. its option on the line.

The file is read strictly: a key that no setting names, or a value of another kind than its setting takes, is refused. The whole is then checked against its mode:

- development listens on `127.0.0.1` alone;
- a store in a directory names it, and a store in memory names none;
- production takes no held clock, no store in memory, and no development identity: its identity is `oidc`;
- `oidc` names its issuers, and development's identity names none; no two issuers share a prefix or an `iss`; each issuer's keys are read over `https`, or `http` on `127.0.0.1` or `localhost`; and with `oidc` the owner is a principal an issuer's token names, `<prefix>:<sub>`.

With `oidc`, a call carries `authorization: Bearer <token>`, a JWS in RS256 or ES256 that an issuer signed: its `iss` names the issuer exactly, its `kid` one of the keys at the issuer's `jwks`, its `aud` the issuer's `audience`; its `exp`, `nbf` and `iat` hold within 30 seconds; and its principal is `<prefix>:<sub>`. A call that states another principal in `munus-principal` is refused. The keys are read through no proxy, whatever the environment says. A token refused is `token_refused`, naming the check it failed; one whose issuer's keys cannot be read, `keys_unavailable`. The keys are read at the first token, again after five minutes or for a `kid` they lack, never twice in a minute, and the last read are used for an hour while a read fails.

Each refusal is `settings_refused`, which names the setting, where its value came from (`default`, `mode`, `file`, `environment` or `flag`), and the change it needs. `munus config check` runs the same reading and check with no server, and `munus config show` gives each setting's value and where it came from.

| Setting | Takes | Default | Production's default | Variable | Option | What it says |
|---|---|---|---|---|---|---|
| `mode` | one of `development`, `production` | `development` | none | `MUNUS_MODE` | `--mode` | How the server runs: `development`, on this machine alone; or `production`, which listens where `listen.address` says and knows each call's principal from an issuer's token alone. |
| `listen.address` | an IPv4 address, as `127.0.0.1` | `127.0.0.1` | `0.0.0.0` | `MUNUS_LISTEN_ADDRESS` | none | The IPv4 address the server listens on. Development listens on `127.0.0.1` alone, which no other machine reaches. |
| `listen.port` | an integer from 0 to 65535 | `7117` | none | `MUNUS_LISTEN_PORT` | `--port` | The port the server listens on; `0` lets the system choose one, which `server.ready` gives. |
| `space` | a text of 1 to 128 characters | `dev` | none | `MUNUS_SPACE` | `--space` | The one space served. |
| `owner` | a text of 1 to 128 characters | `owner` | none | `MUNUS_OWNER` | `--owner` | The principal who owns the space; with `oidc`, one that an issuer's token names, `<prefix>:<sub>`. |
| `clock` | one of `system`, `held` | `system` | none | `MUNUS_CLOCK` | `--clock` | What the server takes its time from: the system's clock, or `held`, one that only a call moves, which development alone allows. |
| `store.kind` | one of `memory`, `directory` | `memory` | none | `MUNUS_STORE_KIND` | `--data` gives `directory` | Where what is served is kept: in `memory`, lost at a stop, which development alone allows; or in the `directory` that `store.data` names. The line's `--data` sets it to `directory`. |
| `store.data` | a path of 1 to 4096 characters | none | none | `MUNUS_STORE_DATA` | `--data` | The directory that keeps the store and the development token, made when it is missing; named where `store.kind` is `directory`, and only there. |
| `identity.kind` | one of `development`, `oidc` | `development` | none | `MUNUS_IDENTITY_KIND` | none | How a call's principal is known: `development`, the principal each call states, believed, with the development token, which development alone allows; or `oidc`, from a token that an issuer of `identity.issuers` signed, its principal `<prefix>:<sub>`. |
| `identity.issuers` | a list of 1 to 8 tables, each of `issuer`, `jwks`, `audience` and `prefix`, the first two texts of 1 to 1024 characters, `audience` of 1 to 128, and `prefix` a lowercase letter then up to 31 lowercase letters, digits and `-` | none | none | `MUNUS_IDENTITY_ISSUERS` | none | The issuers whose tokens `oidc` takes, named there and only there, in the file as `[[identity.issuers]]` tables, or the variable as a JSON list of them: each its `iss`, exactly; `jwks`, the address of its keys, `https`, or `http` on `127.0.0.1` or `localhost`; the `audience` its tokens must name; and the `prefix` its subjects are named under, of its own. |

A file that sets every setting at its default in development:

```toml
mode = "development"
space = "dev"
owner = "owner"
clock = "system"

[listen]
address = "127.0.0.1"
port = 7117

[store]
kind = "memory"

[identity]
kind = "development"
```

A file of production, trusting two issuers, one whose `iss` is no address, its owner a principal that the first's tokens name:

```toml
mode = "production"
owner = "app:operator:7"

[store]
kind = "directory"
data = "/var/lib/munus"

[identity]
kind = "oidc"

[[identity.issuers]]
issuer = "platform"
jwks = "https://platform.example/auth/jwks.json"
audience = "munus-prod"
prefix = "app"

[[identity.issuers]]
issuer = "https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE"
jwks = "https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE/keys"
audience = "munus"
prefix = "eks"
```
