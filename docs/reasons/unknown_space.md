# unknown_space

The server serves no space of this name.

Its code is `not_found`: what the command was asked about does not exist. A command that gives it ends with exit class 3, not found.

## Causes

The space is misspelt, or the server was started with another `--space`: a server serves one space.

## What to do

Call the space that the server's `server.ready` line names.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `space` | The space that the route named, as it came. |

## See also

- `munus describe unknown_space` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
