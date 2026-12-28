# The command line's profile

A person or an agent reaches a served munus, one whose identity is an issuer's (`oidc`, as [a platform's token](tokens.md) states it), by its URL, with a credential that the issuer made. The profile is that user's own file: which server, where its credential comes from, and how output is shown. A development server on the same machine needs none: a line names its data directory with `--data`, or, where it has none, its port with `--port`, and its token is read from the directory that keeps it.

## Where it is

`$MUNUS_PROFILE`, else `$XDG_CONFIG_HOME/munus/profile.toml` where that variable is an absolute path, else `~/.config/munus/profile.toml`. No file at the default place is no profile. A file that `MUNUS_PROFILE` names must be there.

## What it holds

```toml
server = "http://127.0.0.1:7117"
space = "dev"
credential = ["<program>", "<argument>", "..."]
credential_wait = 30
output = "human"
```

- `server` is the URL of the served munus, `https://<host>[:<port>]`, port 443 where none is named, or `http://<host>[:<port>]` for a server on this machine or a private network, as `munus config show` gives it back. Over `https`, the server's certificate is checked against the authorities this machine trusts, for the server's host. A server written `http://` whose host has no address of this machine or a private network is never called, so the credential never crosses the internet in clear: the command is refused `server_untrusted`, with the cause `in_clear`, and nothing is sent.
- `space` is the space a session's start reaches at that server, `dev` by default, as the server's own `space` setting names it. A session keeps it, so only `register` and `rule` read it.
- `credential` is a command that prints a credential for the server on its standard output, the program first, then its arguments; for example a platform's own command line, as `<platform> auth token --audience munus`. Never the credential itself: a refusal of this key names it and says the kind of its value, never the value.
- `credential_wait` is the most seconds that command runs, a whole number from 1 to 600, 30 by default.
- `output` is `json`, the default, or `human`, the readable form.

Each is optional, and no other key is taken. A key the profile does not have, a value of the wrong kind, a URL the client does not take, or a file that is no TOML refuses every line `invalid_setting`, naming the file and the key, and what was set, but never a text, since a credential may have been written there by mistake: it gives a text's length, `credential`'s kind alone, and a URL's scheme, host and port, with `(hidden)` in place of a user and a password, and of a path, a query or a fragment, so that what to take off is seen and not what it held; or its scheme alone, where an `@` follows a `/`, a `\`, a `?` or a `#` after the scheme, any of which may then be a password's, or where the rest is no URL.

## The order

| Value | Its flag | Its variable | The profile's key | Its default |
|---|---|---|---|---|
| the server | `--server` (`register`, `rule`, `redrive --owner`) | `MUNUS_SERVER` | `server` | none |
| the space | `--space` (`register`, `rule`, `redrive --owner`) | `MUNUS_SPACE` | `space` | `dev` |
| the credential | none: a secret is never an argument | `MUNUS_TOKEN` | `credential` | none |
| the credential command's time | none | none | `credential_wait` | 30 seconds |
| the form | `--human` | `MUNUS_OUTPUT` | `output` | `json` |

A flag wins, then the variable, then the file, then the default. `munus config show` gives each value and where it came from, `default`, `file` or `environment`, beside the server's settings, and where the file is looked for; for the credential, it names `MUNUS_TOKEN` or the command's program, never the credential. Where the command's first word names no program, by its path or its name on `PATH`, that word is shown nowhere, as it may be the credential itself written in the wrong place: `credential`, the setting, stands for it.

A session keeps the server it registered at. Its later calls go there, each with a credential got as the profile says when it is made.

## The credential

A credential is never written in the profile, in a session's file or on a line, and munus never prints it, logs it or passes it to another program.

- **From `MUNUS_TOKEN`:** an agent is given a short-lived one in its environment. It is read as it is, the white space around it left out.
- **From the command:** munus runs the program with its arguments as the profile lists them, through no shell, with nothing on its standard input; it reads the credential from its standard output, the white space around it left out, and never reads its standard error. It runs once for each process that makes a call, and once more where the server refuses the credential, the call then made once more.
- **In its time:** the command runs in a process group of its own, which has no terminal to read. Where it has not printed its credential, closed its output and ended within `credential_wait`, the group is killed, any program it started and left holding its output among them, and the line is refused. A command that signs in where it is run, not in a browser, is run once by hand first.

A credential is one line of visible ASCII characters, at most 8 KiB. A call carries it in one header, and a server reads a call's head into 16 KiB: a longer one is refused before any call, so that no act is left unsure by a server's 431. The refusals, each with its fix in the registry (`munus describe <reason>`):

| Reason | When |
|---|---|
| `no_server` | no `--data` and no `--server`, and no token kept for a development server at the line's `--port`; or, with no `--port`, no `MUNUS_SERVER`, no `server` in the profile, and none kept at port 7117 |
| `no_credential` | a served munus, and neither `MUNUS_TOKEN` nor a `credential` command |
| `credential_unusable` | the command's first word names no program, or the command could not be started, exited with another status than 0, did not end within `credential_wait`, or printed nothing, more than one line, a space, a control or a character beyond ASCII inside the credential, or more than 8 KiB; or `MUNUS_TOKEN` held such a text. `source` says where it came from, `MUNUS_TOKEN`, the command's program, or `credential` where the first word names none, and `why` says which, never what it printed |
| `credential_refused` | the server did not take it: from the command, got again once and refused again; from `MUNUS_TOKEN`, at once |

## The leaves

`register`, `rule` and `redrive --owner` reach a served munus by `--server`, `MUNUS_SERVER` or the profile; `--data`, `--port` or both name a development server instead, whatever `MUNUS_SERVER` or the profile names, and neither is given with `--server`. Every leaf that speaks to a plane after them, `send`, `take`, `answer`, `report`, `refuse`, `release`, `cancel`, `redrive`, `pull`, `attend`, `cursor`, `card`, `read`, `wait` and `again`, calls the server its session registered at, a served one as a development one, with the same output and refusals. A served session states no principal: the plane reads it from the credential, so `munus session` and `register` show none.

`serve`, `migrate`, `config check` and `config show` reach no plane, and take no `--server`: a server's settings are its own, on its own machine. `session` and `describe` call no server.
