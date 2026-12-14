# The command line's profile

A person or an agent reaches a served munus, one whose identity is an issuer's (`oidc`, as [a platform's token](tokens.md) states it), by its URL, with a credential that the issuer made. The profile is that user's own file: which server, where its credential comes from, and how output is shown. A development server on the same machine needs none: a line names its data directory with `--data`, and its token is read from there.

## Where it is

`$MUNUS_PROFILE`, else `$XDG_CONFIG_HOME/munus/profile.toml` where that variable is an absolute path, else `~/.config/munus/profile.toml`. No file at the default place is no profile. A file that `MUNUS_PROFILE` names must be there.

## What it holds

```toml
server = "http://127.0.0.1:7117"
credential = ["<program>", "<argument>", "..."]
output = "human"
```

- `server` is the URL of the served munus, `http://<host>:<port>`, as `munus config show` gives it back. The client speaks HTTP alone: an `https://` URL is not taken.
- `credential` is a command that prints a credential for the server on its standard output, the program first, then its arguments; for example a platform's own command line, as `<platform> auth token --audience munus`.
- `output` is `json`, the default, or `human`, the readable form.

Each is optional, and no other key is taken. A key the profile does not have, a value of the wrong kind, a URL the client does not take, or a file that is no TOML refuses every line `invalid_setting`, naming the file and the key.

## The order

| Value | Its flag | Its variable | The profile's key | Its default |
|---|---|---|---|---|
| the server | `--server` (`register`, `rule`) | `MUNUS_SERVER` | `server` | none |
| the credential | none: a secret is never an argument | `MUNUS_TOKEN` | `credential` | none |
| the form | `--human` | `MUNUS_OUTPUT` | `output` | `json` |

A flag wins, then the variable, then the file, then the default. `munus config show` gives each value and where it came from, `default`, `file` or `environment`, beside the server's settings, and where the file is looked for; for the credential, it names `MUNUS_TOKEN` or the command's program, never the credential.

A session keeps the server it registered at. Its later calls go there, each with a credential got as the profile says when it is made.

## The credential

A credential is never written in the profile, in a session's file or on a line, and munus never prints it, logs it or passes it to another program.

- **From `MUNUS_TOKEN`:** an agent is given a short-lived one in its environment. It is read as it is, the white space around it left out.
- **From the command:** munus runs the program with its arguments as the profile lists them, through no shell, with nothing on its standard input; it reads the credential from its standard output, the white space around it left out, and never reads its standard error. It runs once for each process that makes a call, and once more where the server refuses the credential, the call then made once more.

A credential is one line of visible ASCII characters, at most 16 KiB. The refusals, each with its fix in the registry (`munus describe <reason>`):

| Reason | When |
|---|---|
| `no_server` | no `--data`, no `--server`, no `MUNUS_SERVER`, and no `server` in the profile |
| `no_credential` | a served munus, and neither `MUNUS_TOKEN` nor a `credential` command |
| `credential_unusable` | the command could not be started, exited with another status than 0, or printed nothing, more than one line, a space, a control or a character beyond ASCII inside the credential, or more than 16 KiB; or `MUNUS_TOKEN` held such a text. `source` says where it came from, and `why` says which, never what it printed |
| `credential_refused` | the server did not take it: from the command, got again once and refused again; from `MUNUS_TOKEN`, at once |

## The leaves

`register` and `rule` reach a served munus by `--server`, `MUNUS_SERVER` or the profile; `--data` names a development server instead, and the two are not given together. Every leaf that speaks to a plane after them, `send`, `take`, `answer`, `report`, `refuse`, `release`, `cancel`, `pull`, `attend`, `cursor`, `read`, `wait` and `again`, calls the server its session registered at, a served one as a development one, with the same output and refusals. A served session states no principal: the plane reads it from the credential, so `munus session` and `register` show none.

`serve`, `migrate`, `config check` and `config show` reach no plane, and take no `--server`: a server's settings are its own, on its own machine. `session` and `describe` call no server.
