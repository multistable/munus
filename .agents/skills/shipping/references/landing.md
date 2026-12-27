# From a pull request that has been read to `main`

How a change that has been read reaches `main`: what to settle first, the
record, the merge's message, `cargo xtask land`, the walk it may start, and
the report. This file states no rule. The sixth step of "How a change is
made", in `CONTRIBUTING.md`, says when a change is accepted and who may
land it;
`docs/review.md` says what the record is and who resolves a thread;
`GOVERNANCE.md` says what guards `main` and who merges; the root hub says
that a change reaches `main` by `cargo xtask land`.

## Whose change it is

`land` merges a change that a code owner or Dependabot opened, and leaves
any other. The last items of the sixth step of `CONTRIBUTING.md` say how
Dependabot's is accepted, and what a change from a person outside waits
for.

## A change that Dependabot opens

It is read and accepted as the sixth step says, by the skill `reviewing`,
and then landed as any other. Nobody of the project wrote its branch, so:

- **Behind `main`, or a conflict.** The fifth step of `CONTRIBUTING.md` says
  how any pushed branch is brought up to date, and it holds of this one.
  The sixth step says what a merge of `main` is to the change, with a
  conflict and with none. In a clone for this, never the checkout you land
  from:

  ```sh
  gh pr checkout <n>          # its branch
  git merge origin/main       # never a rebase
  git rev-parse HEAD HEAD^1   # the merge's id, then its first parent's
  cargo xtask remainder <its first parent's id> <the merge's id>
  cargo xtask verify
  git push
  ```

  `remainder` and `land` need the git that the sixth step names. Run
  `remainder` only where `git merge` made a commit: where it says
  "Already up to date.", `HEAD` is your own last commit, and there is no
  merge to read. Where `remainder` says that nothing came from elsewhere,
  git made the merge with no conflict: leave its commit's message as git
  writes it, with no `Co-Authored-By` line. The sixth step's sentence on a
  merge of `main` says why such a commit carries none, and `land` asks the
  merge's message to end with that line wherever a commit of the pull
  request carries one. Where it shows a difference, somebody resolved a
  conflict, you or a merge driver or setting of the user's or of the
  system's; one in the checkout's own `.git/config` or
  `.git/info/attributes` counts as git's own, and shows nothing: the same
  sentence says what that makes of you, the table of "Who answers for a
  contribution", in `CONTRIBUTING.md`, gives
  the line that the merge's commit then ends with, and that part is read
  before a record names the head.

- **A mend,** where `ci-ok` is red on it, is a commit of its own pushed to
  the same branch, in the form that "Who answers for a contribution" gives
  for whoever writes it. Whoever writes a mend wrote a part of the change:
  the sixth step says who may then read it, accept it and land it.
- **The head moved since the read,** by your push or by anyone's: the record
  names the old head, `land` refuses, and what moved is read before a record
  names the new head, as `docs/review.md` says of any commit added after a
  read.
- **A held path.** Where the change touches one, `land` passes the owners'
  bypass itself and says so in a note; `GOVERNANCE.md`, under "Who merges",
  has such a change merged so. Nothing has shown that merge on GitHub yet:
  the tests of `tools/xtask/tests/land/merge.rs` hold the command line
  alone. After the first such landing, read the pull request's state
  yourself: `gh pr view <n> --json state,mergeCommit`.

## Settle what moved since the read

`docs/review.md`, under "The answers, and the record", says what a record
speaks for, and what becomes of a commit added after a read.

```sh
gh pr view <n> --json headRefOid,isDraft,mergeStateStatus
cargo xtask remainder <the commit that was read> <the head>   # all of the head that the read did not cover
```

Have each commit added since read, a merge of `main` among them, for what it
changed, before the record names the head: `remainder` shows what they
changed that neither the commit read nor `main` holds, in one diff, then
their messages, and `land` notes each merge of `main` that git's own merge
does not make.

**Review threads.** The same section says who answers a thread and who
resolves it. `land` gives each open thread as a finding at the thread's
own file and line.

## The title, ready, the record

The last steps before `land`, in their one order, since the first starts
`ci-ok` again:

1. **The title.** `land` makes the merge's subject of the pull request's
   title and its number. Where the title is not a commit's title, correct
   it now, before the record and before the last wait for `ci-ok`: the head
   of `.github/workflows/ci.yml` says what an edit of a title does to a
   run. A title corrected after `ci-ok` passed leaves the head with a run
   still going, and `land` refuses until it ends.

   ```sh
   gh pr edit <n> --title '<a commit's title>'
   gh pr checks <n> --watch
   ```

2. **Ready.** The fifth step of `CONTRIBUTING.md` says how long a pull
   request is a draft. `land` refuses a draft, and marks nothing ready
   itself: `gh pr ready <n>`.
3. **The record,** as `answering.md` of the skill `reviewing` writes it:
   `gh pr comment <n> --body-file <file>`. `docs/review.md` gives the
   record's first line, the only one `land` reads, and says what that line
   shows. Write the head's full commit, as
   `gh pr view <n> --json headRefOid --jq .headRefOid` prints it. Post the
   record as a comment of its own and never edit it; when the head moves,
   post another.

## The merge's message

The pull request is squashed, so its one message is all of the change's
words that reach the history of `main`. `docs/review.md`, under "What is
read", says who writes it, when, and from what. No check holds what it says
beyond its trailers, as the text of `tools/xtask/src/args/land/message.rs`
says. Say what the change is and why, as the tree is written.

Put it in a file outside the checkout, since `land` runs only from a
checkout that holds nothing but `main`. The same text says what `land` does
with the file and when it refuses it:

- leave out every `Test-Change` and `Known-Finding` line: `land` gathers
  them from the pull request's commits;
- end the file with the last line that "Who answers for a contribution", in
  `CONTRIBUTING.md`, gives for the commits of whoever wrote the change, in a
  paragraph of its own.

## `cargo xtask land`

Run it from a clean checkout of `main`, never from the change's branch: it
is the `land` of `main` that must judge the change.

```sh
git switch main
git pull --ff-only
cargo xtask doctor --land                               # once on a machine: `gh` starts
cargo xtask land <n> --message <file> --check           # every check, and no merge
cargo xtask land <n> --message <file>                   # merges at the head it checked
```

The text of `tools/xtask/src/args/land.rs` tables the checks in their order.
Its exits are those of `tools/AGENTS.md`:

| Exit | It means | Do |
|---|---|---|
| 0 | merged: `merged=<commit>` on standard output; under `--check`, `would-merge=<head>` | read the notes on standard error |
| 1 | refused by one check: one finding or several, as for each open thread or each line of the message's file, each `[land] path:line: what — fix: the move` | make each move, and run it again |
| 2, with no line `merged=` | `gh` or git failed, and nothing is known | run the command the line names; where it says that the merge's outcome is not known, read the pull request's state before anything else |
| 2, after a line `merged=` | the merge happened, and the walk did not start | start the walk with the command the line names, and read its run |

Read a finding's place: it is where the fact lives, the page that states the
rule, a thread's own line, or the line of the message's file. A finding at
`GOVERNANCE.md` says that GitHub did not merge, and gives everything `gh`
printed: a rule of `main` that refused, or `gh` itself failing.

`land` reads the pull request from GitHub, and from git the files of one
that changes more than the 3,000 GitHub lists. In the checkout it moves no
ref and writes no file of the tree: git's store of objects alone may grow.

## The walk

`docs/kit.md`, under "Walking the model and the kernel", says when `land`
starts the walk of the model and the kernel, and who reads its run. `land`
prints `walk=` and does not wait.

```sh
gh run list --workflow ci.yml --event workflow_dispatch --limit 1     # the run that was started
gh run watch <id>                                                     # until it ends
gh run view <id> --log-failed                                         # a red walk: the seed, the step, what each side gave
gh run download <id>                                                  # the walks it kept
```

A walk that failed found a step on which the model and the kernel differ.
The same section of `docs/kit.md` says how to replay it and how to walk its
seed again. `docs/review.md` says what such a difference is and that nobody
chooses between the two sides in passing: report it, with the seed and the
step, as an issue.

## The report

When the change is on `main`, tell whoever asked for it:

- the pull request, and the merge's commit that `land` printed;
- each finding of the read with its answer, as the record lists them;
- each note that `land` printed: a trailer no stage read, the bypass;
- the walk's run, if one was started, and its result once it ends;
- what waits for a person: a change `land` left for the maintainer, an
  issue that a finding was left with, a red walk.
