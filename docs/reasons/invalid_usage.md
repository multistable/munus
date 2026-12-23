# invalid_usage

The command was called in a form that it does not take.

Its code is `usage`: the command was called in a form it does not take. A command that meets it ends with exit class 2, usage.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

Two options that exclude each other are given together, an option is given twice, a value is given where the command takes none, a send to a list of addresses is given an option that names what one address is owed, such as `--wake`, or the line holds more words than a line may, or a word longer than one may, as a list of many addresses given word by word does.

## What to do

Call the command as its template shows (`--help`). With `option`: leave it out, or send to each address alone. With `words` or `characters`: use fewer, shorter words; give a long list in a file with `send --to-file`.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `usage` | The form that the command takes, as its template writes it. |

It also carries, beyond the keys it declares:

| Key | What it holds |
|---|---|
| `option` | The option the call gave that its form does not take beside the rest of the call, as the line spells it, such as `--wake` beside a list of addresses; of several, the first the command's template names: a text, carried where an option is the cause, and left out otherwise. |
| `words` | The most words a line holds after the program's name, which the line passed, such as `64`: a whole number as a text, carried where that is the cause, and left out otherwise. |
| `characters` | The most characters one word of the command's line holds, which a word of the line passed, such as `128`: a whole number as a text, carried where that is the cause, and left out otherwise, as where the line also passes `words`, which is counted first. |

## See also

- `munus describe invalid_usage` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
