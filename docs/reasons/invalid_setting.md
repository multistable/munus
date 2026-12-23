# invalid_setting

A setting's value is not one that the setting takes.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The variable or the settings file gives a value that is misspelt, or that belongs to another version of `munus`.

## What to do

Set the setting to one of the values that `expected` gives, or unset it.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `setting` | The setting, as it is named, such as `MUNUS_OUTPUT`. |
| `value` | What was set; in words where a credential may have been written there by mistake: a URL by its scheme, host and port, with `(hidden)` in place of whatever else it holds, or by its scheme alone where an `@` follows a `/`, a `\`, a `?` or a `#` after the scheme, any of which may then be a password's, or where the rest is no URL; any other text by its length. |
| `expected` | The values that the setting takes. |

## See also

- `munus describe invalid_setting` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
