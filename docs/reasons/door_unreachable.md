# door_unreachable

The door names a URL at which the plane never rings a bell.

Its code is `invalid_input`: the input does not have the shape the command takes. A command that meets it ends with exit class 6, invalid input.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The URL is in a scheme other than `http` and `https`; it names a user or a password, or no host; its host is written as an address that is not public, such as this machine's, a private network's or a cloud's metadata service, which the server's `doors.allow` does not name; or it is in `http` at an address of no private network, where a bell is rung in `https` alone.

## What to do

Open the door again at an `https` URL with no user or password, or in `http` within a range the server's `doors.allow` names; for a door inside its network, ask whoever runs the server to name the range there.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `url` | The URL the door names, as it came. |
| `why` | Why no bell is ever rung there, in the server's words. |

## See also

- `munus describe door_unreachable` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
