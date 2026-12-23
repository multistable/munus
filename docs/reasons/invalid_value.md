# invalid_value

An option's value is not of the type that the option takes.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The value has another type, lies outside the option's range, or is not one of the values that the option allows.

## What to do

Give the option a value of the type that the command's `--help` states for it.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `option` | The option whose value was refused. |
| `value` | The value, as it was given. |
| `expected` | The type of value that the option takes. |

## See also

- `munus describe invalid_value` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
