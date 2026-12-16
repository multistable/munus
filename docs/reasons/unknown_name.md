# unknown_name

No path of the tree and no registered name is the one that was asked about.

Its code is `not_found`: what the command was asked about does not exist. A command that gives it ends with exit class 3, not found.

## Causes

The name or the path is misspelt, or it belongs to another version of `munus`.

## What to do

Run a command that the next actions give: a description of the nearest valid names or, where none is near, the command that lists what exists.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `name` | The name or the path, as it was asked about. |

## See also

- `munus describe unknown_name` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
