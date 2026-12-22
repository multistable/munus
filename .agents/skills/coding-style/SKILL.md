---
name: coding-style
description: >-
  How Rust, Python and TypeScript are written here: modules and sizes,
  closed sums, failure as a value, suppressions, ports as one value, the
  one output, doc comments, names and messages, and what speed and a bound
  cost. Use when planning, writing or reviewing code under crates/,
  tools/, models/ or sdk/typescript/, before the first edit of a .rs, .py
  or .ts file, or when verify reports a finding of Clippy, rustdoc, the
  TypeScript compiler, oxlint, STRUCT-001, STRUCT-006, LINTS-002,
  PORT-001, SUM-001 or OUT-001.
metadata:
  globs: "crates/**/*.rs tools/**/*.rs models/**/*.py sdk/typescript/**/*.ts"
---

# Coding style

How code is written in this repository. The rules are stated once, in the
hubs (`AGENTS.md`), and most are held by a lint. This skill does not repeat
them: it says how to meet each one, and names a file on `main` that does it
well. Load only the reference that the task touches.

## Before writing

1. Read the root hub, [`AGENTS.md`](../../../AGENTS.md), and each hub on the
   way down to the file you change. The rules of each hold there, and the
   deepest hub's `## Language` gives the words to use.
2. Decide where the code goes before you write it. Load
   [`architecture`](../architecture/SKILL.md) when the change adds a crate or
   a module, moves code, or adds a dependency.
3. For a test, load [`writing-tests`](../writing-tests/SKILL.md) as well.
4. Open the example that the reference names for the kind of code you
   write, and write yours the same way. Do not invent a second way.

## Which reference

| You are | Load |
|---|---|
| adding a module or a folder of modules, or a file nears 500 lines | [`modules.md`](references/modules.md) |
| writing a sum or a `match`, a call that can fail, or a suppression | [`sums-and-failure.md`](references/sums-and-failure.md) |
| reaching a program, a file, a variable or the clock; writing output; keeping state | [`ports-and-output.md`](references/ports-and-output.md) |
| writing a doc comment, a comment, a name, or the message of a finding | [`words.md`](references/words.md) |
| making something faster, reading the store in a loop, or setting a bound | [`speed.md`](references/speed.md) |
| changing a model under `models/` | [`python.md`](references/python.md) |
| changing the TypeScript client under `sdk/typescript/` | [`typescript.md`](references/typescript.md) |

## Where each rule is stated, and what holds it

| Rule | Stated in | Held by | Reference |
|---|---|---|---|
| sizes of a file, a function, a folder | the root hub | `STRUCT-001`, `clippy::too_many_lines`, `STRUCT-006`; in TypeScript, oxlint's `max-lines` and `max-lines-per-function` | `modules.md` |
| a closed sum is matched in full | the root hub | `clippy::wildcard_enum_match_arm`, `SUM-001` in the kernel; in TypeScript, `switch-exhaustiveness-check` | `sums-and-failure.md` |
| no panic, no `unsafe` | the root hub | `[workspace.lints]` of the root `Cargo.toml` | `sums-and-failure.md` |
| a suppression names its lint and its reason | the root hub; `tools/AGENTS.md` | `clippy::allow_attributes`, `LINTS-002`, `KNOWN-001`; in TypeScript, `ban-ts-comment` and an unused directive (`oxlint`, TS2578) | `sums-and-failure.md` |
| ports arrive as one value | the root hub | `PORT-001` | `ports-and-output.md` |
| the clock is a parameter, nothing sleeps | the root hub | the disallowed methods of `clippy.toml` | `ports-and-output.md` |
| nothing prints but the one output | the root hub; `crates/cli/AGENTS.md` | `OUT-001`, `clippy::print_stdout`, `clippy::print_stderr`; in TypeScript, `no-console` | `ports-and-output.md` |
| every public item is documented | `[workspace.lints]` of the root `Cargo.toml` | `missing_docs`, the rustdoc lints | `words.md` |
| a finding's form and its words | `tools/AGENTS.md` | the tests of `tools/xtask/src/finding.rs` | `words.md` |
| a model is a pure state machine | `models/AGENTS.md` | each model's tests | `python.md` |

## Judging a change

```sh
cargo xtask verify --fast   # the lints alone, while you write
cargo xtask verify          # the change and its tests, before you push
```

`verify` judges only what the change affects, and prints one finding a
line. Fix each finding as its `fix:` says. `tools/AGENTS.md` gives the exit
codes and the other options.

## Never

- Never silence a lint to pass: no `#[allow]`, no `#![allow]`, no
  `ast-grep-ignore` comment, and no row added to `known.toml`. Fix the code,
  or suppress the one item with its reason, as `sums-and-failure.md` shows.
- Never edit a generated file or a generated line by hand. Change its
  source, and run `cargo xtask gen`.
- Never move existing tests to get under a size: a moved test reads as a
  removed one (`TEST-016`). Split the code by meaning, as `modules.md`
  shows.
