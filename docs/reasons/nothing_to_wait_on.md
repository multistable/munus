# nothing_to_wait_on

The wait's id names no task that the session sees, and no message it sees that opened one.

Its code is `not_found`: what the command was asked about does not exist. A command that meets it ends with exit class 3, not found.

**Who can clear it:** `caller`. Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.

## Causes

The id is a send's own, the receipt's `id`, which names the act and not the task it opened; it names a message that opened no task, as an answer or a reply, which joined the task its `about` names; it is misspelt; or it names a task or a message that the session may not see, which is answered alike, so that the session learns nothing of what it may not read ([§8.3](../spec/kernel.md#83-project)).

## What to do

Wait on the id the send's receipt names in `opened`: its task, or its message where it stated a list. An answer or reply opened no task: wait on the task its `about` names, as `munus read` shows it.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `id` | The id that the wait named, as it came. |

## See also

- `munus describe nothing_to_wait_on` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
