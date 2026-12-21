# From a finished branch to a pull request that can be read

How the author of a change takes it from a branch to a pull request whose
`ci-ok` is green on a description that is finished. This file states no
rule. `CONTRIBUTING.md`, under "How a change is made", gives the steps, and
"Who answers for a contribution" gives the form of a commit and of an
agent's text; `tools/AGENTS.md` gives the trailers; `.github/workflows/ci.yml`
says what starts a run and what cancels one.

## On a branch

The second and the fifth step of `CONTRIBUTING.md` put a change on a branch
and bring it in by pull request, and `GOVERNANCE.md` says that `main` takes
nothing else.

```sh
git switch -c <branch> origin/main     # a branch of its own, from `main`
```

## Judge it first

The third step is `cargo xtask verify`, which judges the change against
`main`; `tools/AGENTS.md` gives its exits and its options. Run it before
each push, and mend each finding as its `fix:` says. The fourth step asks
for a file under `changes/` where the change touches a surface:
`docs/versioning.md` has the table of surfaces and the file's form.

## The commit

Write the message in a file, and commit with it:

```sh
git commit -F <file>
```

- **Its trailers.** A test removed, skipped or loosened, and a known
  finding added, are answered by a trailer, in the form of the two
  `git commit` lines of `tools/AGENTS.md`. Git reads a trailer only in the
  message's last paragraph, so keep that paragraph to trailers alone; read
  `changing-tests.md` of the skill `writing-tests`.
- **Its last line.** The table of "Who answers for a contribution" says
  what an agent's commit ends with, and what a person's carries.
- **Check them** before you push: `git log origin/main..HEAD --format='%H%n%(trailers)'`
  prints each commit's trailers as git reads them.

## The push

The fifth step of `CONTRIBUTING.md` says what becomes of a branch once it is
pushed. Bring it up to date before the first push, and whenever `main`
moves:

```sh
git fetch origin main
git merge origin/main        # never a rebase; resolve a conflict here, and commit the merge
git rev-parse HEAD HEAD^1    # the merge's id, then its first parent's
cargo xtask remainder <its first parent's id> <the merge's id>   # what of the merge git did not make
cargo xtask verify           # again, after the merge
git push -u origin <branch>
```

`remainder` needs the git that the sixth step of `CONTRIBUTING.md` names.
Run `remainder` only where `git merge` made a commit: where it says
"Already up to date.", `HEAD` is your own last commit. The sixth step of
`CONTRIBUTING.md` says what a merge of `main` is to the change, with a
conflict and with none, and `remainder` says which this one is: one line
that nothing came from elsewhere where git made it alone, and otherwise
what a hand or a merge driver or setting of the user's or of the system's
resolved, which makes it a commit of yours that ends as "Who answers for a
contribution" says; one in the checkout's own `.git/config` or
`.git/info/attributes` counts as git's own, and shows nothing. Its commit
is read like any other that is added after a read. Where resolving it
changed a test, the trailer that answers for the test goes in
the merge commit's own message, and `cargo xtask land` gathers it with the
rest, as the text of `tools/xtask/src/args/land/message.rs` says.

## The pull request

The same step says that a pull request is a draft until it has been read.
Write the description in a file, by the sections of
`.github/pull_request_template.md`, and end it with the line that "Who
answers for a contribution" gives for an agent's text:

```sh
gh pr create --draft --base main --title '<the commit's title>' --body-file <file>
```

**Finish the title and the description before you wait for `ci-ok`.** The
head of `.github/workflows/ci.yml`, its first forty lines, says what an
edit of either does to a run. `docs/review.md`, in its last paragraph, says
why a record is never written there.

## `ci-ok`

`GOVERNANCE.md` says that `ci-ok` is the one required check. The root hub's
commands watch it and read a red run:

```sh
gh pr checks <n> --watch                                   # until `ci-ok` answers
gh run list --commit <the head> --workflow ci.yml          # every run of the workflow on the head
gh run view <id> --log-failed                              # a red run's failed steps
```

- **Red.** Each job's summary says what to read. Mend the change in a
  commit of its own, run `cargo xtask verify`, and push.
- **A cancelled run beside a green one.** A run that an edit or a newer push
  cancelled ends with a failed `ci-ok`, and it is the latest run of the
  head: GitHub then holds the merge, and so does `cargo xtask land`, whose
  finding names the run. Run it again, and wait: `gh run rerun <id>`. The
  text of `tools/xtask/src/args/land/green.rs` says which run decides.
- **Behind `main`.** `GOVERNANCE.md` says what GitHub asks of a branch
  before it merges. Merge `main` as above and push; the new head is judged
  again.

## Hand it to its reader

The sixth step of `CONTRIBUTING.md` says who reads a change, and
`docs/review.md` how. Give the reader the pull request's number and the
head's full commit, `gh pr view <n> --json headRefOid`. Answering the read
is `answering.md` of the skill `reviewing`; a fix is a commit of its own on
the same branch, pushed as above, never a rewrite of what was read.
