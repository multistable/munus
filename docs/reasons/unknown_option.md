# unknown_option

The command takes no option of this name.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The option is misspelt, or it belongs to another command or another version of `munus`.

## What to do

Use an option that the command's `--help` lists; the next actions give the nearest ones or, where none is near, that `--help`.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `option` | The option, as it was given. |

## See also

- `munus describe unknown_option` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
