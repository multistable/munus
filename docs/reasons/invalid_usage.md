# invalid_usage

The command was called in a form that it does not take.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

## Causes

Two options that exclude each other are given together, an option is given twice, or a value is given where the command takes none.

## What to do

Call the command in the form that its template shows, which its `--help` prints.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `usage` | The form that the command takes, as its template writes it. |

## See also

- `munus describe invalid_usage` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
