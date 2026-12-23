# turn_ended

The act or the pull named a turn that has ended.

Its code is `refused`: the plane's state or one of its rules refused the act. A command that meets it ends with exit class 4, refused by state or rule.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The turn stayed open past its time, one hour by default from its first pull; or a pull, or an act made in it such as a `send`, named it after its `attend` ended it.

## What to do

Give an `attend` or a pull up. Make a `send` again, under a new id, with `turn` stated as `none`.

## Details

A refusal for this reason carries no details.

## See also

- `munus describe turn_ended` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
