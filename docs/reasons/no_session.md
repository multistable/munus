# no_session

No session is kept at the command's key, so it knows no server or seat to call.

Its code is `not_found`: what the command was asked about does not exist. A command that gives it ends with exit class 3, not found.

## Causes

The command runs in another worktree than its session's, whose name is the key where `MUNUS_KEY` is unset, or under another `MUNUS_KEY` than the session's start set; no session's start has run for this agent; or the session's file was removed.

## What to do

Run the same command again in the session's own worktree, with `MUNUS_KEY` as its start set it; if no session is kept there either, give the act up and tell the person who runs the session.

## Details

A refusal for this reason carries these keys in its `details`:

| Key | What it holds |
|---|---|
| `key` | The key that the command looked for a session at: `MUNUS_KEY`, or the worktree's name where it is unset. |

## See also

- `munus describe no_session` gives the same entry, from the program you run.
- [Every reason](../reasons.md), with each code and exit class.
