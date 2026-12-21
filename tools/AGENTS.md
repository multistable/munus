The repository's own tools, each named in its `## Map`.
What each may import: `crates/map.toml`.

## Rules

- **`cargo xtask verify` is the one way a change is judged,** on a laptop, in a hook and in CI, so that each place gives the same verdict. Held by `xtask/tests/verify/`.
- **Exit `0` is clean, `1` findings, `2` a failed tool, which a finding outranks,** so that a caller reads one number. Findings go to standard output, one a line; a failed tool's line and the notes, to standard error. Held by `xtask/tests/verify/`.
- **A finding is one line, `[LINT-ID] path:line: what — fix: how`,** so that people, agents and tools read one shape. A tool's own code is its id (`E0425`, cargo's lint as its note names it); `--format json` and `--format github` render the same fields. Held by the tests of `xtask/src/finding.rs` and `xtask/src/report/render.rs`.
- **`verify` runs what the change affects, and no laptop runs a whole tier,** so that a change is judged in seconds; CI runs the rest (`xtask/src/stages/mod.rs`). A changed file runs the tests of a crate holding or reading it, and of a tool linking one, one hop (`xtask/src/change/affected.rs`). Held by `xtask/tests/verify/selection.rs`.
- **A stage that did not run says so, with why, in its note,** so that a skipped stage is never taken for a passed one; a stage that ran adds what it chose and why, where it chose. `xtask/src/change/changed.rs` says the base, and what runs outside git.
- **A stage only decides, and `verify` alone prints and exits.**
- **Every stage is reached from `stages::standard` alone,** so that one list is what `verify` runs.
- **A stage reaches programs, files and the clock only through the one `System` value,** so that no test does any of the three, but `xtask/tests/system/` writes files; ast-grep by `Invocation::parser` alone. Held by the fake of `xtask/tests/verify/`, `clippy::disallowed_methods` and `ast-grep`.
- **The workspace's lints are set once, in `[workspace.lints]` of the root `Cargo.toml`, and each is denied,** so that `cargo clippy` alone gives `verify`'s verdict. Every crate inherits them, by `cargo::missing_lints_inheritance` and `LINTS-001`.
- **A suppression is `#[expect(lint, reason = "…")]` on the item where the lint fires,** so that it is judged where it sits and fails once stale. Held by `clippy::allow_attributes` and `LINTS-002`.
- **The known findings only shrink,** so that debt is never added in silence. Held by `known` and `KNOWN-001`.
- **A test removed, skipped, loosened or unhooked needs a trailer that names it with a reason,** so that coverage never falls in silence. Held by `TEST-016`; a test the runners' own lists lose, by the job `kept` (`xtask/src/ci/kept.rs`).
- **A lint enters with a case that must fail and one entry of `xtask/src/finding/lints/`,** so that it is known to bite and `cargo xtask explain` answers for it; `xtask/tests/verify/main.rs` states where each kind keeps its case. Held by `xtask/tests/lints/`.
- **The map lint judges a crate by its folder and declared dependencies, and its modules by their uses,** so that what may import what is a fact. Held by `map` and `MAP-011`. `xtask/src/lib.rs` tables the order of `xtask`'s modules, and says what holds it.
- **The dependencies meet `deny.toml`,** so that no licence, source or second way to a supplier enters unseen. Held by `deny` and `MAP-006`.
- **A member outside `crates/` states `publish = false`,** so that a tool is never published. Held by `package`.
- **A new exact copy of code fails, and one the base holds does not,** so that pasted code never enters in silence. Held by `jscpd`.
- **Every hub holds its class's allowance, its fixed form and its generated lines, and what it names resolves; a skill's index holds its allowance, and its name is its folder's and none Claude Code keeps,** so that what agents read stays short, true and loaded. Held by GUIDE-001 to GUIDE-004.
- **Rust code is held by the compiler and Clippy first, by an ast-grep rule where a syntax pattern holds it, and by a stage of `xtask/src/rules/` only where neither can,** so that each rule has the cheapest holder that bites.
- **A test may run 4 seconds,** so that a slow test is found when it lands. Held by `TEST-027`.
- **Each tool that `verify` runs has one pin, in one home,** so that a laptop and CI run one version. Held by `PIN-001`.
- **`cargo xtask gen` alone writes the generated files,** so that one command mends a stale one. Held by `gen` and `OUT-003`.
- **`verify` rewrites no file, and writes into the tree only what `site/.gitignore` names,** so that a run leaves the checkout as it was: all else is in `<target>/xtask/`. A stale `Cargo.lock` stops `cargo xtask` by cargo's error, the binary by `PIN-002`.
- **`replay` follows the kit's page, and holds a run to `../spec/passed.txt`, which a pass leaves only as `../docs/kit.md` says,** so that no pass ends unseen. Held by `replay/tests/` and the stage `replay`.
- **`cargo xtask ci` makes every decision of `.github/workflows/ci.yml`,** so that each is code with tests. Held by `xtask/tests/ci/` and `ci`.
- **`cargo xtask semantic` asks perch the rules of `../.perch/rules/` of a pull request's code, reports each break, and judges each rule over its labelled cases in `../.perch/cases/`,** so that no rule is trusted on the model's own confidence; none gates until its owner approves it. Held by `xtask/tests/semantic/`.
- **`cargo xtask land` runs `main`'s own code and reads a pull request from GitHub alone, through `gh`,** so that no change lands itself; a refusal is a `land` finding; a note names each merge plain git did not make. Held by `xtask/tests/land/`; nothing holds that a merge goes by `land`.
- **`cargo xtask hook` answers an agent's session and always exits `0`,** so that its own failure never reads as a refusal; it holds nothing, and `xtask/src/args/hook.rs` says what it does. Held by `xtask/tests/hook/`.
- **A message says what happened, and its fix what to do, each in full sentences with identifiers in backticks,** so that a finding needs nothing beside it. No "please", "sorry", "illegal", "bad", "soon", "new" or "currently".

## Map

<!-- begin generated map -->
- `a2a-kit/`: runs A2A's conformance kit against munus.
- `replay/`: replays the conformance kit's vectors against a driver of three calls.
- `replay-machine/`: replays the kit's vectors through the machine, in its tests alone.
- `xtask/`: judges a change (`cargo xtask verify`), lands it (`land`), answers an agent's session (`hook`), writes every generated file (`gen`) and checks the pinned tools (`doctor`).
<!-- end generated map -->

## Language

Owns:

- **finding**: one thing wrong with a change: a lint's id, a path and a line, what happened, and the fix.
- **tool failure**: a tool that could not do its work, which is never the change's fault.
- **move**: what clears a refusal: a `land` or `hook` finding's fix.
- **hook**: the tool's answer to one event of an agent's session.
- **host**: the program that runs an agent's session.
- **event**: a moment of a session that a hook answers.
- **guard**: the hook before a shell command.
- **stage**: one part of `verify`, a lint or a run of tests.
- **outcome**: what a stage or a run found, and which tools failed.
- **note**: a line on standard error that moves no exit code.
- **pin**: the version of a tool, as its one home states it.
- **known finding**: a finding that `known.toml` records with its reason; `verify` does not report it.
- **changed set**: every path that differs from the base, committed or not, and every untracked file that git does not ignore.
- **generator**: a crate's example that writes files the repository commits, one entry of `GENERATORS`.
- **generated file**: what a generator writes, never edited by hand.

Translates at: each module of `xtask/src/stage/` and `stages/`, `xtask/src/gen/report.rs`, `xtask/src/rules/structural.rs` and `xtask/src/map/workspace.rs`, where a tool's own report becomes findings.

Never says: error, for a finding; gate, for a stage.

Synonyms to avoid: check, for stage; problem and violation, for finding.

## Commands

```sh
cargo xtask  # every command
cargo xtask verify [--all]  # what the change affects; `--all`: every stage
cargo xtask verify --base REF  # measured against REF
cargo xtask verify --fast  # the lints alone; `--tests`, the tests alone
cargo xtask verify --format json  # the same findings as JSON, one a line; or `github`
cargo xtask gen  # every generated file; `--check` writes none
cargo xtask explain ID  # a lint's rule, reason, fix, holder and case; alone, every id
cargo xtask semantic  # each rule over its cases; with no key, the form alone
cargo nextest run -p xtask  # this crate's tests
.github/ci-smoke.sh  # after a CI change: `ci-ok` bites, passes
cargo run -q -p replay -- PATH...  # against the kernel's driver
cargo nextest run -p xtask -E 'test(/^(lints|map|site|guides|dependencies|jscpd|kernel)::/)'  # the cases of the planted faults
git commit -m '<subject>' -m 'Known-Finding: <LINT> "<key>" <reason>'  # admits one entry; KNOWN-001's fix prints it
git commit -m '<subject>' -m 'Test-Change: <path>::<test> <reason>'  # answers for one test; TEST-016's fix prints it
ast-grep test --config tools/xtask/src/rules/ast-grep/sgconfig.yml --skip-snapshot-tests  # the structural rules' cases
```

## Pointers

- [`xtask/src/lib.rs`](xtask/src/lib.rs), the contract
