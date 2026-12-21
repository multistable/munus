# invalid_usage

The command was called in a form that it does not take.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

## Causes

Two options that exclude each other are given together, an option is given twice, a value is given where the command takes none, or a send to a list of addresses is given an option that names what one address is owed, such as `--wake`.

## What to do

Call the command in the form that its template shows, which its `--help` prints; where `option` is carried, a list takes no such option: send to each address alone, or leave the option out.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `usage` | The form that the command takes, as its template writes it. |

It also carries, beyond the keys it declares:

| Key | What it holds |
|---|---|
| `option` | The option the call gave that its form does not take beside the rest of the call, as the line spells it, such as `--wake` beside a list of addresses; of several, the first the command's template names: a text, carried where an option is the cause, and left out otherwise. |

## See also

- `munus describe invalid_usage` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
