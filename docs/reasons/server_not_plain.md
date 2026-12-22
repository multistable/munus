# server_not_plain

The session at the command's key names a server whose host is not plain, in itself or in an act it keeps, so the command calls no server.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

## Causes

An earlier release kept the session, or an act whose answer was lost, for a server whose host this release does not take, as every munus client reads a host the same way only where it is plain: an IPv6 address in brackets, an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number. A host such as `127.1`, `0177.0.0.1` or a name outside ASCII is not plain. The command sent nothing, to that host or to any other.

## What to do

Run `munus register` at the same key, naming the server plainly: a name outside ASCII in its `xn--` form, an IPv4 address as four decimal numbers. It gives up each act kept for the old spelling, unsent, listing them.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `key` | The key the session is kept at: `MUNUS_KEY`, or the worktree's name where it is unset. |
| `server` | The server the session names, or one an act it keeps was sent to, whose host is not plain; given only where it reads as a scheme, a host and a port and nothing else, and left out otherwise. |

## See also

- `munus describe server_not_plain` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
