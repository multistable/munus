// SPDX-License-Identifier: Apache-2.0
/**
 * The member's types, reasons and examples are what `gen.ts` writes from the wire's schemas,
 * registry and fixtures, never edited by hand: a schema, the registry or a fixture that changed,
 * or a generated file edited, is found here.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { stale } from "../gen.ts";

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
