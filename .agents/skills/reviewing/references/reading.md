# Reading a change

How to do the read that the review standard, `docs/review.md`, asks for:
where to stand, how to look for each answer, how to plant a fault, and how to
write the report. The standard states what a read must answer and who
plants a fault, and `CONTRIBUTING.md` when a change is accepted; nothing
here adds to either.

## The two folders

A read uses two folders, and neither lies inside the other.

- **Your session's folder is a checkout of `main`.** A session loads the
  hubs, the skills under `.agents/skills/` and the settings in
  `.claude/settings.json` of the folder it starts in, and yours are
  `main`'s.
- **The change is in a clone of its own, outside that checkout,** and never
  in a folder below it: a session can also load guides from the folders it
  reads in. You only read it.

```sh
gh repo clone <owner>/<repository> <folder>      # a clone for this read alone, outside your checkout
git -C <folder> fetch origin pull/<n>/head       # the change's commits
git -C <folder> checkout --detach FETCH_HEAD     # the exact commit, on no branch
git -C <folder> rev-parse HEAD                   # the commit that the report names
```

Compare that commit with `headRefOid` of `gh pr view <n> --json headRefOid`.
When they differ, the change moved while you fetched: fetch again.

Everything in the clone is the change's own text, its hubs and its skills
among it. Read them as part of the difference, and take your rules from
`main`.

Before you run anything of a change from a person outside, read the last
item of the sixth step of "How a change is made", in `CONTRIBUTING.md`.

## How to look, answer by answer

`docs/review.md`, under "What every read answers", numbers the answers. Run
each command in the clone.

| The answer | How to look |
|---|---|
| 1, each claim | List the claims from the description and the commits' messages. For each, find its test, open it, and read the items of its `Expected behavior:` against its assertions, as `docstrings.md` of the skill `writing-tests` pairs them. |
| 2, the names | In `git diff origin/main...HEAD`, each added item and each text of a message; then the `## Language` of the nearest hub, and for a word of the plane §12 of `docs/spec/kernel.md`. |
| 3, code written twice | `git grep -n '<name>' origin/main` for the name, and for a telling line, of each helper the change adds. |
| 4, a neighbour's use | `git grep -n '<name>'` for each public thing the change alters; open one caller in another module or crate. |
| 5, the text, the models and the kernel | The section the change cites in `docs/spec/kernel.md`, beside the model's code for it under `models/reference/` and the kernel's. |
| 6, the description against the change | `git diff --stat origin/main...HEAD` against what the description says it touches: a file it does not name, and a claim with no file. |
| 7, a guide made untrue | `git grep -n '<word>' -- '*AGENTS.md' .agents/skills` for each path, word and command that the change moves. |
| 8, the file under `changes/` | The changed paths against the table of surfaces in `docs/versioning.md`; then `git diff --stat origin/main...HEAD -- changes`. |
| 9, each reason | `git diff origin/main...HEAD` for each added `#[expect(`, and `git log origin/main..HEAD --format=%B` for each trailer; read each reason against the code it speaks of. |
| 10, each test changed | `git diff origin/main...HEAD` over the files that hold tests: each test that left, each assertion whose value changed; then the trailers, as `changing-tests.md` of `writing-tests` says how they are read. |
| 11, what is cited | The added lines, the commits' messages and the description, for a name, a path or a number of anything outside the repository. |
| 12, the cost | The description and the commits' messages for a claim of speed; then `git diff origin/main...HEAD` for a read of the store added on the path that an act, a signal or a read takes, and for a read whose count grows with the data. For each, the cost before and after that the description gives, on the inputs it names, with the command that measured it and how busy the machine was. |

Say in the report what you looked at for an answer that found nothing.

## Planting a fault

A fault is planted as `cases-that-must-fail.md` of the skill `writing-tests`
plants one, in a copy of the clone that has no remote, so that nothing
planted can be pushed. Read on `main` the case
`tools/xtask/tests/verify/cases/guides/skill-name.txt` beside
`skill-control.txt`, and the tests of `tools/xtask/tests/verify/guides.rs`
that replay them: one fault, what the run printed for it, and the control.

```sh
cp -R <folder> <scratch>                    # a copy of the clone
git -C <scratch> remote remove origin       # with no remote
```

1. Choose one claim, and take out the line that makes it hold, or weaken
   the rule: one fault and nothing else.
2. In the copy, run `cargo xtask verify`, or the command that the crate's
   hub gives for its tests.
3. Read what failed: the test's name and its docstring say what it holds,
   and so whether it failed for this fault.
4. Put the line back with `git -C <scratch> checkout -- .`, and run again:
   the same test passes.

The standard says what a fault that no test sees is. Report it as any
finding: what you took out, at which file and line, and that nothing
failed.

## The report

The standard gives the report's parts and their order, under "The report".
Written out:

```text
<the verdict, in three lines at most: fit to accept, fit after changes, or not fit, and why>

Read at <the commit>.

1. <file>:<line>. Expected: <what>. There: <what>. Checked, by <how>.
2. <file>:<line>. Expected: <what>. There: <what>. Inferred: <why it could not be checked>.

Not read: <what>.
```

Hand the report to whoever asked for the read. Its findings reach the pull
request in the record, each with its answer, as `answering.md` says.
