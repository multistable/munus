# missing_option

An option that the command requires is not given.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The command was called without one of the options that its template requires.

## What to do

Give the option that `details` names, with a value of the type that the command's `--help` states.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `option` | The option that the command requires. |

## See also

- `munus describe missing_option` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
