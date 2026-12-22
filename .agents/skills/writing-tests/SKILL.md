---
name: writing-tests
description: >-
  How tests are written here: the docstring that says each test's scenario
  and its expected behavior, where each kind lives, how it is named, what
  it may touch, the fake machine of xtask, the case that must fail for each
  lint, snapshots, and what changing a test costs. Use when planning or
  writing a test, adding a lint, changing or removing a test, or when verify
  reports TEST-002, TEST-005, TEST-016, TEST-017, TEST-027, TEST-028,
  TEST-029, [rewrite] or a failing test.
metadata:
  globs: "crates/**/tests/** crates/**/src/**/tests.rs tools/**/tests/** tools/xtask/src/rules/ast-grep/tests/** models/**/tests/** sdk/typescript/tests/**/*.ts"
---

# Writing tests

How tests are written in this repository. The rules are the root hub's and
`tools/AGENTS.md`'s, and one more: every test says its scenario, in the
form that `docstrings.md` states. This skill says how to meet them, with a
test on `main` for each pattern. Load
[`coding-style`](../coding-style/SKILL.md) too: a test is code.

## Before writing a test

1. Read the hubs on the way down to the code under test. A crate's hub names
   its tests and the command that runs them.
2. Decide what the test holds, as one sentence. That sentence is its name.
3. Write its docstring before its body: that sentence, then `Scenario:`, the
   situation it sets up, then `Expected behavior:`, one item for each
   outcome it will assert ([`docstrings.md`](references/docstrings.md)).
4. Write the test before the fix, run it, and see it fail for the reason you
   expect. A test never seen to fail proves nothing.
5. Put it where its kind goes, and let it touch only what its kind may
   ([`layout.md`](references/layout.md)).
6. Assert the whole value: the whole finding, the whole command line, the
   whole output. A part lets the rest change in silence.

## Which reference

| You are | Load |
|---|---|
| writing any test: first its docstring | [`docstrings.md`](references/docstrings.md) |
| writing any test: where it goes, its name, what it may touch, its time | [`layout.md`](references/layout.md) |
| adding a lint, a rule of the map or a check of the census | [`cases-that-must-fail.md`](references/cases-that-must-fail.md) |
| changing, renaming, moving or removing a test; a snapshot; a model's test | [`changing-tests.md`](references/changing-tests.md) |

## The lints that hold tests

| Id | What it refuses | Its cases |
|---|---|---|
| `TEST-002` | a unit test that names the file system, the network, a process or the environment | `tools/xtask/src/rules/ast-grep/tests/test-002-test.yml` |
| `TEST-005` | a test whose docstring is missing, lacks a part of the form, or states `Expected behavior:` before `Scenario:` | `tools/xtask/tests/verify/rules/docstring.rs`, `typescript.rs` |
| `TEST-016` | a test removed, skipped, loosened or unhooked with no `Test-Change` trailer that gives a reason | `tools/xtask/tests/verify/weakened.rs` |
| `TEST-017` | a test that asserts nothing | `tools/xtask/src/rules/ast-grep/tests/test-017-test.yml` |
| `TEST-027` | a test that runs past its time allowance | `tools/xtask/tests/verify/rules.rs` |
| `TEST-028` | a test that names a path outside its crate, as a literal, in a form `verify` cannot see the file it reads by | `tools/xtask/src/rules/ast-grep/tests/test-028-test.yml` |
| `TEST-029` | a TypeScript test of any shape but a top-level `test("<name>", …)` named by a plain string, or `node:test` imported under another name | `tools/xtask/src/rules/ast-grep/tests/test-029-*-test.yml` |
| `[rewrite]` | a cargo configuration that tells tests to write their snapshots again | `tools/xtask/tests/verify/selection/rewrite.rs` |

## Running tests

```sh
cargo nextest run -p munus-wire                  # one crate's tests
cargo nextest run -p xtask -E 'test(/^guides::/)'   # one module of a test binary
cargo test --doc -p munus-wire                   # one crate's doc tests
cargo xtask verify --tests                       # the tests the change affects, as verify runs them
```

Each hub's `## Commands` gives its crate's own.

## When a test conflicts with the specification

The specification, `docs/spec/kernel.md`, is the source, and the models are
the oracle. When a test you must pass asks for what the specification does
not say, or the specification and a model disagree, do not change the test,
the model or the specification to make it pass. Report the test's path and
name, the section of the specification, and what each says; then stop.

## Never

- Never weaken a test to make it pass: never remove an assertion, loosen a
  value, skip it, or switch a crate's tests off.
- Never write a snapshot or a generated file by hand.
- Never make a test sleep, read the clock, or depend on the order in which
  tests run.
