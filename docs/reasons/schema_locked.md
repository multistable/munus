# schema_locked

Another migration holds the schema's lock: this one waited `waited` seconds for it, and changed nothing.

Its code is `transient`: the command could not finish, and the same call may succeed later. A command that meets it ends with exit class 7, transient.

## Causes

Two runs of `munus migrate` on the same schema overlap, as when two releases' jobs start at once, or one starts while another still moves a large store; or a migration was killed while a statement of it was in flight, and its lock is let go only once that statement ends, when the server ends its session.

## What to do

Run the same migration again once the other one ends; a killed migration's lock is let go when the statement it had in flight ends.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `schema` | The schema whose lock another migration holds. |
| `waited` | How many seconds this migration waited for the lock, a fraction of one among them. |

## See also

- `munus describe schema_locked` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
