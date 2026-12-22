# Where a test goes, its name, and what it may touch

## Where each kind of test lives

| Kind | Where | Read |
|---|---|---|
| a module's unit tests | `#[cfg(test)] mod tests { … }` at the end of the module | `tools/xtask/src/stages/guides/claims.rs` |
| a module's unit tests, when they are long | `#[cfg(test)] mod tests;` in the module, and `tests.rs` beside it in the module's folder | `crates/cli/cli/src/line/tests.rs` |
| a crate's integration tests | one binary, `tests/<word>/main.rs`, that lists a module for each concern | `crates/wire/tests/wire/main.rs` |
| the tool's commands | a binary for each, over the fake machine | `tools/xtask/tests/verify/main.rs`, `tools/xtask/tests/ci/main.rs` |
| a public item's use | its doc comment's `# Examples`, run as a doc test | `crates/wire/src/exit.rs` |
| the program as a reader meets it | the host's tests, against snapshots | `crates/hosts/munus/tests/munus/main.rs` |
| a model's | `tests/test_<concern>.py` in the model | `models/reference/tests/test_switches.py` |
| the TypeScript client's | `tests/<module>.test.ts`, each test a top-level `test(` of `node:test`, with no `describe`; assertions from `node:assert/strict` | `sdk/typescript/tests/generated.test.ts` |

A binary's `main.rs` opens with a `//!` block that says what the binary
holds, then its `mod` lines. When a module of a binary
grows parts, they go into a folder of its name, as
`tools/xtask/tests/verify/selection.rs` and `tools/xtask/tests/verify/selection/`
do.

A test reads a committed file at compile time, with `include_str!`, so that
the test does no input or output and its crate is rebuilt when the file
changes. Read `ROOT_MANIFEST` and `MAP` in `tools/xtask/tests/verify/fake.rs`,
and the first lines of `crates/wire/tests/wire/main.rs`.

## Its name is what it holds

A test's name is a sentence in snake case that says what holds, so that a
failure reads as the claim that broke:

- `a_change_to_a_crate_with_no_library_leaves_the_doc_tests_out_and_says_why`,
  in `tools/xtask/tests/verify/selection.rs`;
- `a_first_doc_line_is_the_first_line_of_the_module_s_docs`, in
  `tools/xtask/src/stages/guides/tree.rs`: an apostrophe is `_s_`;
- a lint's case opens with its id: `guide_002_a_hub_past_its_lines_and_its_tokens_fails`,
  in `tools/xtask/tests/verify/guides.rs`;
- a model's test opens with `test_` and the rule's name in the
  specification: `test_c1_two_overlapping_exclusive_claims`, in
  `models/reference/tests/test_switches.py`;
- a TypeScript test's name is the sentence in plain words, a string:
  `the types, the reasons and the examples are what the generator writes from the wire`,
  in `sdk/typescript/tests/generated.test.ts`.

Never a name that says nothing (`works`, `basic`, `test_1`), and never two
claims joined where two tests would each fail alone. The same sentence opens
the test's docstring, which `docstrings.md` gives.

## The body: arrange, act, assert

Read the body of `verify_on_a_clean_tree_exits_zero_and_prints_no_finding`
in `tools/xtask/tests/verify/contract.rs`; `docstrings.md` gives it whole,
with its docstring:

```rust
    let fake = Fake::clean();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
```

Three blocks, a blank line between each: what the world is, the one call,
and what holds. Every test asserts something (`TEST-017`). Assert the whole
value with `assert_eq!`: the whole finding line, as `UNRESOLVED_LINE` in
`tools/xtask/tests/verify/selection.rs` is, or the whole command line. A
message on an `assert!` says what was expected, as a fact.

## What a test may touch

**A unit test** meets the root hub's rule on tests this way. `TEST-002`
refuses a `#[cfg(test)]` module that names `std::fs`, `std::net`,
`std::process` or `std::env`, so pass what the code reaches as a port, and
give the test a fake of it (`coding-style`, `ports-and-output.md`).

- **To give a test the time,** pass a clock. `cli`'s census reaches a time
  limit with a `Clock` whose limit has passed, and never waits; see `Clock`
  in `crates/cli/cli/src/answer.rs`. The one test that measures the system's
  own clock says so in its `#[expect]`: read
  `crates/cli/cli/tests/cli/time.rs`.
- **To draw at random,** take the seed as a parameter, as `walk` in
  `models/reference/kernel/explore.py` does.
- **To wait for an event,** wait on it, never for a span of time; and let no
  test depend on another having run.

**The tests of `xtask` start no program and touch no file and no clock.**
They run the tool over `Fake`, in `tools/xtask/tests/verify/fake.rs`:

| To | Write |
|---|---|
| start from a clean tree that every stage passes | `Fake::clean()` |
| answer a program, the first key the command line holds winning | `.answering("cargo clippy", exits(101, CLIPPY))` |
| give a file the run reads | `.with_file("/r/…", text)` |
| put the tree in git, with a changed set | `.in_git(tracked, untracked)` |
| run a command of the tool | `run("verify", &fake)` |
| hold what was started | `fake.ran("uv run --locked pytest")`, `fake.lines(key)` |

What a program answers in a fake is what it printed in a real run, cut to the
fields the stage reads, never invented: the doc comment of `UNRESOLVED` in
`tools/xtask/tests/verify/selection.rs` says what run printed it.

**The host's tests are the one place a test starts the program.** They run
the built `munus` as a reader meets it, with no variable but the case's own,
and compare its streams and its exit class with snapshots
(`crates/hosts/AGENTS.md`). A rule that a crate below holds is tested there,
not in the host.

**A test that needs a store** takes what the root hub's rule on ports gives
it, and never a fake of the store, which has none.

## Its time

A test runs within 4 seconds (`TEST-027`); nextest marks one slow at 2. A
test past its allowance is timed again alone before it is a finding
(`tools/xtask/src/rules/time.rs`). Make a slow test smaller, or give it a
fake; never raise the allowance.
