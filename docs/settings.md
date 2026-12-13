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
- production takes no held clock, no store in memory, and no development identity. This version builds none of what production needs, so every production start is refused;
- a file that `doors.token` names is one the server can read, and holds a token.

Each refusal is `settings_refused`, which names the setting, where its value came from (`default`, `mode`, `file`, `environment` or `flag`), and the change it needs. `munus config check` runs the same reading and check with no server, and `munus config show` gives each setting's value and where it came from.

| Setting | Takes | Default | Production's default | Variable | Option | What it says |
|---|---|---|---|---|---|---|
| `mode` | one of `development`, `production` | `development` | none | `MUNUS_MODE` | `--mode` | How the server runs: `development`, on this machine alone, believing the principal each call states; or `production`, which this version refuses at every start, since the identity it needs, an issuer of tokens, is not built yet. |
| `listen.address` | an IPv4 address, as `127.0.0.1` | `127.0.0.1` | `0.0.0.0` | `MUNUS_LISTEN_ADDRESS` | none | The IPv4 address the server listens on. Development listens on `127.0.0.1` alone, which no other machine reaches. |
| `listen.port` | an integer from 0 to 65535 | `7117` | none | `MUNUS_LISTEN_PORT` | `--port` | The port the server listens on; `0` lets the system choose one, which `server.ready` gives. |
| `space` | a text of 1 to 128 characters | `dev` | none | `MUNUS_SPACE` | `--space` | The one space served. |
| `owner` | a text of 1 to 128 characters | `owner` | none | `MUNUS_OWNER` | `--owner` | The principal who owns the space. |
| `clock` | one of `system`, `held` | `system` | none | `MUNUS_CLOCK` | `--clock` | What the server takes its time from: the system's clock, or `held`, one that only a call moves, which development alone allows. |
| `store.kind` | one of `memory`, `directory` | `memory` | none | `MUNUS_STORE_KIND` | `--data` gives `directory` | Where what is served is kept: in `memory`, lost at a stop, which development alone allows; or in the `directory` that `store.data` names. The line's `--data` sets it to `directory`. |
| `store.data` | a path of 1 to 4096 characters | none | none | `MUNUS_STORE_DATA` | `--data` | The directory that keeps the store and the development token, made when it is missing; named where `store.kind` is `directory`, and only there. |
| `identity.kind` | one of `development` | `development` | none | `MUNUS_IDENTITY_KIND` | none | How a call's principal is known: `development`, the principal each call states, believed, with the development token, which development alone allows. |
| `doors.allow` | a list of at most 32 texts, each an IPv4 or IPv6 address or a range of them in CIDR, as `10.0.0.0/8` | `["127.0.0.1"]` | `[]` | `MUNUS_DOORS_ALLOW` | none | The addresses that are not public which a door's bell may reach, beside every public one: in the file a list of addresses and ranges in CIDR, in the variable the same list as JSON. Development allows this machine's `127.0.0.1`; production none, so a door inside its network is named here, as `10.0.0.0/8`. A cloud's metadata services are never reached, whatever this names. |
| `doors.token` | a path of 1 to 4096 characters | none | none | `MUNUS_DOORS_TOKEN` | none | The file of the workload's token that each bell carries as `authorization: Bearer`, read again at every bell, as a projected token is rotated; with none, a bell carries no token. A start is refused where the file cannot be read or holds no token. |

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
