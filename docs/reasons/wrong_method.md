# wrong_method

The route takes no call of this method.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

## Causes

The call used a method that the route does not take, such as a `GET` of a route that takes `POST`.

## What to do

Make the call again with the method that the answer's `Allow` header names.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `method` | The method of the call, as it came. |

## See also

- `munus describe wrong_method` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
