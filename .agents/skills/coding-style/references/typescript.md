# TypeScript: the client

The TypeScript on `main` is the client under `sdk/typescript/`.
`sdk/typescript/AGENTS.md` holds its rules, its words and its commands. This
file says how a change to it is written. The stage `typescript` judges it:
the compiler, oxlint with its type-aware rules, and Prettier, each a finding
at its file and line.

## Run everything through pnpm and Node

The client is a pnpm project of its own. Install it from its lock, then run
each command of the hub's `## Commands` from its folder. Node runs a `.ts`
file itself, by removing its types: no build comes before a test or the
generator. Never `npx`, a global install, or a package outside the lock.

## Every file opens the same way

```ts
// SPDX-License-Identifier: Apache-2.0
/** A JSON value, as the wire carries it. */
```

Read `sdk/typescript/src/json.ts`: the licence line, then a `/** … */` whose
first sentence says what the module holds.

## What the compiler refuses, and why

- **No syntax that needs a transform** (`erasableSyntaxOnly`): no `enum`, no
  `namespace`, no parameter property. A sum is a union of literal strings,
  as `Position` of `src/wire/waited.ts` is.
- **An export states its types** (`isolatedDeclarations`): its parameters
  and its result, so that each declaration is written from its own file.
- **A relative import names its `.ts` file**, and `import type` brings a
  type alone (`verbatimModuleSyntax`). Read `sdk/typescript/src/index.ts`.
- **An index is read as possibly absent** (`noUncheckedIndexedAccess`), and
  an optional property is never given `undefined`
  (`exactOptionalPropertyTypes`).

## Sums

A closed sum is switched in full, with no default arm: oxlint's
`switch-exhaustiveness-check` refuses a missing arm. An open one, such as a
reason a newer server may send, keeps an arm for the one it does not know,
which says so. [`sums-and-failure.md`](sums-and-failure.md) says why.

## Failure and values

No `any`, no `!`, and no `as` past a check: narrow a value with a guard
instead. Read `isValue` in `sdk/typescript/gen.ts`, which turns what
`JSON.parse` gives into a typed value without a cast. A caught value is
`unknown` until it is narrowed. Nothing prints: `no-console` holds the
package, and `gen.ts` alone may write to the console.

## A call's failure

A call fails with one of five errors under `MunusError`, each saying what
happened, `why`, and what to do next, `fix`, as fields. A program that
handles every kind switches on the `kind` of a `Failure`, the closed sum of
the five, with no default arm, each arm reading its own fields; one that
handles one kind asks its predicate, such as `unsure(error)`,
which knows an error of another copy of the package where `instanceof` does
not. A caller's mistake found before anything is sent is a `RangeError` or a
`TypeError`, never one of the five.

## Promises

Every promise is awaited or returned. `void p` is refused as a dropped
promise is; the one call excused is `test` of `node:test`, by its package.

## Suppressions

One line, naming the rule or the code and why:

```ts
// oxlint-disable-next-line typescript/no-floating-promises -- <why>
// @ts-expect-error <why> (TS2322)
```

Never a whole file. A directive that silences nothing is itself a finding.
Read `sdk/typescript/tests/planted/held.ts`, where each is held in place.

## Names

camelCase in code. A field of the wire keeps the wire's spelling in its
generated type. A duration names its unit: milliseconds in JavaScript's own
options, such as `AbortSignal.timeout`, seconds where the wire says seconds.

## Dependencies

None at run time. A tool enters `devDependencies` at an exact version, and
the install refuses one younger than the age that
`sdk/typescript/pnpm-workspace.yaml` sets.
