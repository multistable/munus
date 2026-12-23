# no_such_turn

The act names a turn that the principal has not pulled, as the seat the act is made as, since it last took that seat, or that it has already attended.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The turn was attended before, under another act's id; the seat was taken again since the pull, as by a session that started anew, which ends every turn open there; the turn was pulled as another seat, or by another principal; its pull was never made, or was refused; or its name was mistyped.

## What to do

Give an `attend` up. Make a `send` again, under a new id, with `turn` stated as `none`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe no_such_turn` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
