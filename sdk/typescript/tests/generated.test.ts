// SPDX-License-Identifier: Apache-2.0
/**
 * The member's types, reasons and examples are what `gen.ts` writes from the wire's schemas,
 * registry and fixtures, never edited by hand: a schema, the registry or a fixture that changed,
 * or a generated file edited, is found here.
 */

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { asked, moduleOf, stale, written } from "../gen.ts";

/**
 * Every generated file is what the generator writes now, and none is left over.
 *
 * Scenario: the files `gen.ts` writes from `crates/wire/schemas/`, `crates/wire/registry.v1.json`
 * and `crates/wire/fixtures/`, against those in `src/` and `tests/`.
 *
 * Expected behavior:
 * - no file is stale, missing, or left in `src/wire/` that the generator would not write.
 */
test("the types, the reasons and the examples are what the generator writes from the wire", () => {
  assert.deepEqual(stale(), []);
});

/**
 * A generated file ends a line only where it holds a newline, as the compiler counts lines.
 *
 * Scenario: every file `gen.ts` writes, of which the wire's fixtures give examples holding U+2028
 * and U+2029, which JSON leaves bare in a string and the compiler counts as a line's end.
 *
 * Expected behavior:
 * - no file holds U+2028 or U+2029 bare, so that a finding of the compiler or the linter in it
 *   names the line a reader sees.
 */
test("a generated file ends a line only at a newline, so that a finding names its line", () => {
  const bare: string[] = [];
  for (const [path, text] of written()) {
    if (/[\u2028\u2029]/u.test(text)) {
      bare.push(path);
    }
  }

  assert.deepEqual(bare, []);
});

/**
 * A reference that names no definition of its schema is refused, never written as any value.
 *
 * Scenario: a schema `called.v1.json` whose one property refers to `#/$defs/Answr`, where its
 * `$defs` holds `Answer` alone.
 *
 * Expected behavior:
 * - writing its module throws, naming the reference and the schema's file.
 */
test("a reference that names no definition is refused, naming it and its schema", () => {
  const schema = {
    title: "Called",
    type: "object",
    properties: { reply: { $ref: "#/$defs/Answr" } },
    $defs: { Answer: { type: "string" } },
  };

  const write = (): string => moduleOf("called.v1.json", schema);

  assert.throws(write, {
    message:
      "The reference `#/$defs/Answr` of `crates/wire/schemas/called.v1.json` names no definition of its `$defs`.",
  });
});

/**
 * The generator writes on no argument and checks on `--check` alone, and refuses any other form.
 *
 * Scenario: the arguments `--chek`, a mistyped check, and `--check --quiet`, a check with an
 * argument it does not take, beside no argument and `--check`.
 *
 * Expected behavior:
 * - no argument is a write, and `--check` alone a check;
 * - each other form is refused, naming the two forms and what was given, so that nothing is
 *   written where a check was meant.
 */
test("the generator refuses an argument it does not take rather than write", () => {
  const forms: readonly (readonly string[])[] = [
    [],
    ["--check"],
    ["--chek"],
    ["--check", "--quiet"],
  ];

  const answers = forms.map((argv) => asked(argv));

  assert.deepEqual(answers, [
    { kind: "write" },
    { kind: "check" },
    {
      kind: "refused",
      why: "`node gen.ts` writes the files and `node gen.ts --check` checks them; it takes no other argument, so `--chek` wrote nothing.",
    },
    {
      kind: "refused",
      why: "`node gen.ts` writes the files and `node gen.ts --check` checks them; it takes no other argument, so `--check --quiet` wrote nothing.",
    },
  ]);
});

/**
 * The generator runs when it is run by a path through a link, as from a checkout reached by one,
 * and not only by its real path.
 *
 * Scenario: a link, in a folder of its own, to the member's folder; `node <link>/gen.ts` run with
 * an argument it does not take, `--nothing`, which a run refuses before it writes.
 *
 * Expected behavior:
 * - it exits 2, refusing the argument: it ran.
 */
test("the generator runs when run by a path through a link", () => {
  const folder = mkdtempSync(join(tmpdir(), "munus-client-link-"));
  const link = join(folder, "member");
  symlinkSync(join(import.meta.dirname, ".."), link);

  try {
    const ran = spawnSync(process.execPath, [join(link, "gen.ts"), "--nothing"], {
      encoding: "utf8",
    });

    assert.equal(ran.status, 2, ran.stderr);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
