# server_not_plain

The session at the command's key names a server whose host is not plain, in itself or in an act it keeps, so the command calls no server.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

An earlier release kept the session, or an act whose answer was lost, for a server whose host this release does not take, as every munus client reads a host the same way only where it is plain: an IPv6 address in brackets, an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number. A host such as `127.1`, `0177.0.0.1` or a name outside ASCII is not plain. An owner's file, which `munus rule` keeps apart from every agent's session under the same state directory, `$XDG_STATE_HOME/munus`, else `~/.local/state/munus`, while its act's answer is lost, can be kept for such a server too, and names that act under `unsure`. The command sent nothing, to that host or to any other.

## What to do

Run `munus register --role <role>` at the key, its server written plainly (outside ASCII, `xn--`); it gives up and lists acts kept for the old spelling. An owner's file has no start: remove it, giving up its act, then rerun.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `key` | The key the session is kept at: `MUNUS_KEY`, or the worktree's name where it is unset. |
| `server` | The server the session names, or one an act it keeps was sent to, whose host is not plain; given only where it reads as a scheme, a host and a port and nothing else, and left out otherwise. |

## See also

- `munus describe server_not_plain` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
