# Settings

Settings say how `munus serve` runs: its mode, where it listens, what it serves and where it keeps it. What a space holds is kept in its store, never in a setting, but for `charter.roles`: roles the server declares, or amends where they differ, as the space's owner at each start before it listens, each a `rule` in the ledger like the owner's own. A role the settings leave out stays as it stands. This page is written from the settings' own table by `cargo xtask gen`, as is the settings file's schema, `crates/cli/cli/schemas/settings.v1.json`, and each row is the entry `munus describe setting <key>` gives: edit the table, never the page.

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
- `oidc` names its issuers, and development's identity names none; no two issuers share a prefix or an `iss`; each issuer's keys are read over `https`, or `http` on `127.0.0.1` or `localhost`; and with `oidc` the owner is a principal an issuer's token names, `<prefix>:<sub>`;
- production serves A2A only where `a2a.public_url` names the address clients call, and takes no other setting of A2A without it; and `a2a.port` is never `listen.port`;
- a file that `doors.token` names is one the server can read, and holds a token; `munus migrate`, which rings no door, does not read it.

With `oidc`, a call carries `authorization: Bearer <token>`, a JWS in RS256 or ES256 that an issuer signed: its `iss` names the issuer exactly, its `kid` one of the keys at the issuer's `jwks`, its `aud` the issuer's `audience`; its `exp`, `nbf` and `iat` hold within 30 seconds; and its principal is `<prefix>:<sub>`. A call that states another principal in `munus-principal` is refused. The keys are read through no proxy, whatever the environment says. A token refused is `token_refused`, naming the check it failed; one whose issuer's keys cannot be read, `keys_unavailable`. The keys are read at the first token, again after five minutes or for a `kid` they lack, never twice in a minute, and the last read are used for an hour while a read fails. A token whose key is held is checked at once, and the keys are read beside it: only a token whose `kid` they lack, or whose issuer has no keys in use, waits for a read, and a server of keys that answers slowly holds up no other.

With `charter.roles`, the start reads the roles the store holds once its space is made, and makes the owner's `rule` of each role the charter names that the store lacks, or holds with another `scope`, `eligible` or `match`: each under the id `charter:<digest>:<role>:<revision>`, the charter's digest's 64 digits and the revision it read, so that the ledger keeps which charter made each change. The log says each change, `charter.applied`, and each role the store holds that the charter leaves out, `charter.extra`, which it keeps as it stands. A role that cannot be made to stand as the charter says refuses the start, `charter_refused`, before it listens, naming the role and the cause: one whose seats are its keys, `scope = "key"`, which keeps that scope whatever a `rule` says, before any `rule` is made; one whose `rule` the plane refuses, or the server cannot make, after the `rule`s of the roles before it; and one that does not stand as the settings say once every `rule` is answered. While it serves, the server refuses each `rule` that names a role of its charter that the plane would admit, `chartered`, a retry of one recorded before answered as it was. While the charter declares any role, the space is closed: a start at a role that does not stand is refused `undeclared`, whoever owns the space, and a runtime takes a role the charter names, or another that stands, which the log names `charter.extra` where the store held it at the start. With no role in the settings, it is closed while today's owner is the principal that declared one of its roles, so naming another owner, or taking the roles out of them, can open it, with no word from the server. An owner's `rule` of a role that another principal declared does not close it; one of a role that did not stand does. A server started on the same store without the roles is closed or open by its own settings.

Each refusal is `settings_refused`, which names the setting, where its value came from (`default`, `mode`, `file`, `environment` or `flag`), and the change it needs. `munus config check` runs the same reading and check with no server, and `munus config show` gives each setting's value and where it came from. It hides the value of `store.password`, as `(hidden)`; the user, the password, the query and the fragment of a URL, each as `(hidden)`, and all of it but its scheme where an `@` follows a `/`, a `\`, a `?` or a `#` after the scheme, any of which may then be a password's, or where the rest is no URL; an issuer's `jwks` that is no URL, and its `issuer` that is none but holds an `@`, as `(hidden: no URL)`; a database's address as it was set where it reads, holding no password then, but by its scheme alone where a `:` before its first `?` and an `@` after it leave its user's part in doubt; and one that does not read with its password hidden, in its user's part, or as `password` or `sslpassword` with all of its query after that, and all of it but its scheme where an `@` follows a `/`, a `\`, a `?` or a `#` after the scheme, as of a URL; and the value of `doors.token` or `store.password_file` where no file is there, as `(hidden: no such file here)`, which a path that is misspelt shows too, or one of another machine. Any other value is shown as it was set. The start's line, `server.ready`, and the refusals of an issuer give the issuers' addresses as `config show` does, and each refusal of an issuer names its prefix beside it. What `config check` passes may carry `warnings`, each the `setting` it is of, what it `says` and its `fix`, of settings that may not do what was meant, such as an issuer named with no `org` ([tokens](tokens.md)); a warning changes nothing that is admitted.

| Setting | Takes | Default | Production's default | Variable | Option | What it says |
|---|---|---|---|---|---|---|
| `mode` | one of `development`, `production` | `development` | none | `MUNUS_MODE` | `--mode` | How the server runs: `development`, on this machine alone; or `production`, which listens where `listen.address` says and knows each call's principal from an issuer's token alone. |
| `listen.address` | an IPv4 address, as `127.0.0.1` | `127.0.0.1` | `0.0.0.0` | `MUNUS_LISTEN_ADDRESS` | none | The IPv4 address the server listens on. Development listens on `127.0.0.1` alone, which no other machine reaches. |
| `listen.port` | an integer from 0 to 65535 | `7117` | none | `MUNUS_LISTEN_PORT` | `--port` | The port the server listens on; `0` lets the system choose one, which `server.ready` gives. |
| `listen.drain` | an integer from 0 to 120 | `0` | `5` | `MUNUS_LISTEN_DRAIN` | none | How many seconds a server stopped by `SIGTERM`, or one that ends itself on finding its store put back under it, serves on, its `/readyz` failing, so that whoever sends it calls stops first; a call it holds, a wait or a held A2A send, is answered at the signal as it then stands, and one that would be held, made after it, is refused `busy` until the drain is over; then it accepts no more, and lets each other call in flight end within ten seconds. `SIGINT` stops at once a server that is not draining. |
| `space` | a text of 1 to 128 characters | `dev` | none | `MUNUS_SPACE` | `--space` | The one space served. |
| `owner` | a text of 1 to 128 characters | `owner` | none | `MUNUS_OWNER` | `--owner` | The principal who owns the space; with `oidc`, one that an issuer's token names, `<prefix>:<sub>`. Where the settings declare no role, naming another can open the space: a role that the former owner declared no longer closes it, and one that the new owner declared does. |
| `clock` | one of `system`, `held` | `system` | none | `MUNUS_CLOCK` | `--clock` | What the server takes its time from: the system's clock, or `held`, one that only a call moves, which development alone allows. |
| `store.kind` | one of `memory`, `directory`, `postgres` | `memory` | none | `MUNUS_STORE_KIND` | `--data` gives `directory` | Where what is served is kept: in `memory`, lost at a stop, which development alone allows; in the `directory` that `store.data` names; or on `postgres`, in the schema `store.schema` of the database `store.url` names, beside the anchor that `store.data` keeps. The line's `--data` sets it to `directory`. |
| `store.data` | a path of 1 to 4096 characters | none | none | `MUNUS_STORE_DATA` | `--data` | The directory that keeps the store, or beside a store on Postgres its anchor, and the development token, or the start's lock where calls are known by issuers' tokens, made when it is missing; named where `store.kind` is `directory` or `postgres`, and only there. |
| `store.url` | an address of 1 to 4096 characters that begins `postgresql://` or `postgres://` | none | none | `MUNUS_STORE_URL` | none | The address of the database a store on Postgres is kept in, `postgresql://<user>@<host>:<port>/<database>`, with no password in any form, and with its TLS in its query, `sslmode=verify-full&sslrootcert=<bundle>`, where `store.ca` names no bundle; each key given once, after decoding and case, and only keys the store reads; production refuses one that does not verify its server against a bundle. Named where `store.kind` is `postgres`, and only there. |
| `store.ca` | a path of 1 to 4096 characters | none | none | `MUNUS_STORE_CA` | none | The CA bundle, PEM, that the server's certificate is verified against, its roots alone: the store then speaks TLS as `verify-full`, as if the address named `sslmode=verify-full&sslrootcert=` with it, which it must then not name itself. |
| `store.password` | a text of 1 to 4096 characters | none | none | `MUNUS_STORE_PASSWORD` | none | The password of the user the address names, given in the environment alone, never in a file or on the line, and never shown: `munus config show` and the start say only that it is set. |
| `store.password_file` | a path of 1 to 4096 characters | none | none | `MUNUS_STORE_PASSWORD_FILE` | none | The file that holds the password, read again at each new connection, so that a password rotated there needs no restart; named in place of `store.password`. |
| `store.schema` | a text of 1 to 128 characters | `munus` | none | `MUNUS_STORE_SCHEMA` | none | The schema the store is kept in, which the database holds and the store never makes: `munus migrate` makes the store's tables there. |
| `store.pool` | an integer from 1 to 64 | `8` | none | `MUNUS_STORE_POOL` | none | How many connections the server holds to the database for its calls, beside one for its courier's loop. |
| `store.timeout` | an integer from 1 to 300 | `10` | none | `MUNUS_STORE_TIMEOUT` | none | How many seconds a connection to the database is waited for, its settings and the store's version read back, before the start or the call that asked for it is refused. |
| `store.migrate_url` | an address of 1 to 4096 characters that begins `postgresql://` or `postgres://` | none | none | `MUNUS_STORE_MIGRATE_URL` | none | The address `munus migrate` and `munus restore` use: one that names the role that owns the store's tables, and the database's own where `store.url` goes through a pooler, since a migration holds a lock of its session's; `store.url` where it names none. Held to the same rules as `store.url`. |
| `identity.kind` | one of `development`, `oidc` | `development` | none | `MUNUS_IDENTITY_KIND` | none | How a call's principal is known: `development`, the principal each call states, believed, with the development token, which development alone allows; or `oidc`, from a token that an issuer of `identity.issuers` signed, its principal `<prefix>:<sub>`. |
| `identity.issuers` | a list of 1 to 8 tables, each of `issuer`, `jwks`, `audience` and `prefix`, and `org` or not, the first two texts of 1 to 1024 characters, `audience` and `org` of 1 to 128, and `prefix` a lowercase letter then up to 31 lowercase letters, digits and `-` | none | none | `MUNUS_IDENTITY_ISSUERS` | none | The issuers whose tokens `oidc` takes, named there and only there, in the file as `[[identity.issuers]]` tables, or the variable as a JSON list of them: each its `iss`, exactly; `jwks`, the address of its keys, `https`, or `http` on `127.0.0.1` or `localhost`; the `audience` its tokens must name; the `prefix` its subjects are named under, of its own; and, for a platform's issuer, which mints the plane's token for people, operators and runs, `org`, the organisation its tokens must name, the space's. A workload's issuer names none, and its tokens assert no run. |
| `doors.allow` | a list of at most 32 texts, each an IPv4 or IPv6 address or a range of them in CIDR, as `10.0.0.0/8` | `["127.0.0.1"]` | `[]` | `MUNUS_DOORS_ALLOW` | none | The addresses that are not public which a door's bell may reach, beside every public one: in the file a list of addresses and ranges in CIDR, in the variable the same list as JSON. A bell is rung in `http` only at an address of this machine or of a private network that this names, and at any other over `https` alone, whatever range holds it: naming NAT64's prefix lets its doors be rung over `https`, never `http`. Development allows this machine's `127.0.0.1`; production none, so a door inside its network is named here, as `10.0.0.0/8`. A cloud's metadata services are never reached, whatever this names. |
| `doors.token` | a path of 1 to 4096 characters | none | none | `MUNUS_DOORS_TOKEN` | none | The file of the workload's token that each bell carries as `authorization: Bearer`, read again at every bell, as a projected token is rotated; with none, a bell carries no token. A start is refused where the file cannot be read or holds no token. |
| `charter.roles` | a list of at most 32 tables, each giving each of `name`, `match`, `lease`, `scope` and `eligible` once: `name` a lowercase letter then up to 31 lowercase letters, digits, `-` and `_`, not `owner`, and named by no other table; `match` one of `exact`, `prefix`; `lease` `none`; `scope` one of `key`, `none`; and `eligible` `any`, or a list of 1 to 32 principals, each a text of 1 to 128 characters, and each once | none | none | `MUNUS_CHARTER_ROLES` | none | The roles the space's owner declares through the settings, in the file as `[[charter.roles]]` tables, or the variable as a JSON list of them, each naming all five of a role's fields: `name`; `match`; `lease`; `scope`; and `eligible`, `any` or the principals it admits. At each start, before it listens, the server reads the roles its store holds and makes, as the space's owner, the `rule` of each one here that it lacks or holds otherwise, its id carrying the charter's digest; a role the store holds and this leaves out is told to the log, and kept. A start where a role cannot be made to stand as this says is refused, and the server refuses every `rule` of a role named here that the plane would admit: these settings are its one writer while every server on the store runs them, as the chart's one server does; a server started on the store without them refuses none. While there is one here, no start at this server declares a role. With none, no role is declared at a start, and where the space's owner has declared none, a principal that has declared none may declare one by `register`. |
| `charter.limits` | a table from a line of §6.7 to its value: `hops`, a count, as `20`, by default `4`; `repeats`, a length, as `24h`, by default `24h`; `rate`, a count in a window, as `20/24h`, by default `30/1h`; `burst`, a count in a window, as `20/24h`, by default `10/1m`; `limit for a pair`, a count in a window, as `20/24h`, by default `20/24h`; `unattended`, a count, as `20`, by default `20`; `gated`, a count, as `20`, by default `100`; `share`, a share, as `1/2`, by default `1/2`; `selections`, a count, as `20`, by default `10000`; `wakes`, a count, as `20`, by default `12`; `fold`, a length, as `24h`, by default `15m`; `wakes share`, a share, as `1/2`, by default `1/2`; each number in at most nine digits, with no `0` before another, a length and a window a number of `s`, `m`, `h` or `d`, at least one | none | none | `MUNUS_CHARTER_LIMITS` | none | The lines of §6.7 that the space's owner sets through the settings, in the file as a `[charter.limits]` table, or the variable as a JSON object, from a line's name to its value in the line's form: a count, `20`; a count in a window, `30/1h`; a length, `24h`; or a share, `1/2`, as the settings' page lists each line with its form and its default. At each start, before it listens, the server reads the owner's lines its store holds and makes, as the space's owner, the `rule` of each line here that it lacks or holds at another value, its id carrying the charter's digest; a line the store holds that this leaves out is told to the log, and kept: it goes back to its default only where a value here says so. Where the start could not read those lines, it serves all the same and the log says so, `charter.unread`, naming none: the next start names them. A start where a line cannot be made to stand is refused, and the server refuses every `rule` that sets a line named here, as it does a role of `charter.roles`. A name that is no line an owner sets and a value of another form than its line's are refused by `munus config check`, and so is a line that no owner sets yet: `showings` and `releases` stand at 3 and 12, and nothing enforces the others, by the clock or the spend on wakes. A send to a list is bounded by `burst` and `rate` as well as by `selections`, each address counted as a send of its own. On Postgres its reads are one round trip each, about seven for each address: a list of 1,000 lands in a second or two, and a list near the default `selections` does not land within the time the shipped clients wait, 30 seconds for a call of the command line and 10 for Python's client. Two servers started on one store with different `charter.limits` each make their own lines stand at their start, so the last to start wins, and each refuses a `rule` of its own lines alone: run every server on a store with the same settings. With none, every line stands at its default, or where an owner's `rule` set it. |
| `a2a.port` | an integer from 0 to 65535 | none | `7118` | `MUNUS_A2A_PORT` | none | The port A2A is served on, at `listen.address`, and never the API's. In development it is the one after `listen.port` where none is given, `7118` after `7117`, and one the system chooses where `listen.port` is `0` or has none after it, or where the one after it is taken; `server.ready` gives it. Where a setting names it, or in production, a port that is taken stops the start, `port_taken`. |
| `a2a.public_url` | an address of at most 4096 characters, `https://` or `http://`, then a host, and a path or none, with no user, query or fragment | none | none | `MUNUS_A2A_PUBLIC_URL` | none | The address clients call A2A at, which every agent's card names and its URL begins with, `<address>/a2a/<space>/<role>/<key>`. Production serves A2A only where this is named. Development serves it always, at `http://127.0.0.1:<port>` where none is named. |
| `a2a.callers` | a table of at most 1024 principals, each a text of 1 to 128 characters that gives the address `<role>/<key>` it acts as | none | none | `MUNUS_A2A_CALLERS` | none | The address each principal acts as when it calls an agent over A2A, in the file as `[a2a.callers]`, `"<principal>" = "<role>/<key>"`, or the variable as a JSON object. In production a principal not named here is refused, and the log says who it was, `caller.unseated`; in development it acts as `a2a/<principal>`. |
| `a2a.root` | an address `<role>/<key>` of at most 128 characters | none | none | `MUNUS_A2A_ROOT` | none | The address whose card the host's own root gives, at `/.well-known/agent-card.json`, for a client that is given a host alone; with none, the root gives no card. |
| `a2a.public_cards` | `true` or `false` | `true` | `false` | `MUNUS_A2A_PUBLIC_CARDS` | none | Whether anyone reads an agent's card, with no credential; where `false`, only a caller that is let in. |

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

[a2a]
public_url = "https://agents.example"
root = "agent/desk"
public_cards = true

[a2a.callers]
"app:agent:7" = "client/7"

[[charter.roles]]
name = "agent"
match = "exact"
lease = "none"
scope = "key"
eligible = "any"

[[charter.roles]]
name = "runner"
match = "prefix"
lease = "none"
scope = "none"
eligible = ["app:runner:1", "app:runner:2"]
```
