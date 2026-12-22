// SPDX-License-Identifier: Apache-2.0
/**
 * A retry crosses languages: one the Python client wrote, with `Retry.to_json`, is read whole by
 * `Retry.fromJSON`, hashes to its own digest here, is sent again by `again` and settled with its
 * receipt, and is written back by `toJSON` as the object Python wrote.
 *
 * `fixtures/retry.json` was written once, offline, by the Python client of the same commit, from
 * `sdk/python`, and is never written here:
 *
 *     PYTHONPATH=src uv run --offline --frozen python -c '<the script>'
 *
 * where the script makes `Client("http://127.0.0.1:1", lambda: "t", principal="ana")`, replaces its
 * `_kept` with one that prints `retry.to_json()`, and sends `agent/ana` to `agent/bo` the content
 * `{"text": "é\u2028", "most": 2**53 - 1, "zero": -0.0, "nested": [[1, [2.5, "b"]], []],
 * "\ufb01": "ligature", "\U0001F600": "face"}`, with `deadline=4102444800` and `id="c-crossed"`:
 * a non-ASCII letter, a line separator, the largest whole number a double holds, a negative zero,
 * nested lists, and two keys whose order by UTF-16 is not their order by code point.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { digestOf } from "../src/digest.ts";
import type { Fields } from "../src/digest.ts";
import { Retry } from "../src/retry.ts";
import { served } from "./served.ts";

const server = served();

/** The retry the Python client wrote, as text. */
const WRITTEN = readFileSync(join(import.meta.dirname, "fixtures", "retry.json"), "utf8");

/** The retry the Python client wrote, as the object its JSON is. */
function written(): Record<string, unknown> {
  const read: unknown = JSON.parse(WRITTEN);
  assert.ok(typeof read === "object" && read !== null && !Array.isArray(read));
  return { ...read };
}

/** The act whose bytes `body` are, as JSON reads them. */
function actOf(body: string): Fields {
  const act: unknown = JSON.parse(body);
  assert.ok(typeof act === "object" && act !== null && !Array.isArray(act));
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- an act's fields as JSON gave them, which the digest judges
  return act as Fields;
}

/**
 * `Retry.fromJSON` reads the retry Python wrote whole, field for field.
 *
 * Scenario: the fixture's text, read by `Retry.fromJSON`.
 *
 * Expected behavior:
 * - each of its six fields is the one Python wrote, the body's text unchanged.
 */
test("a retry python wrote is read whole", () => {
  const retry = Retry.fromJSON(WRITTEN);

  assert.deepEqual({ ...retry.toJSON() }, written());
  assert.equal(retry.principal, "ana");
  assert.match(retry.body, /"zero":-0\.0/u);
});

/**
 * The act a Python retry holds hashes, here, to the digest Python gave it.
 *
 * Scenario: the fixture's body, parsed, and its digest made by `digestOf`.
 *
 * Expected behavior:
 * - the digest is the retry's own.
 */
test("a retry python wrote hashes to its own digest", async () => {
  const retry = Retry.fromJSON(WRITTEN);

  const digest = await digestOf(actOf(retry.body));

  assert.equal(digest, retry.digest);
});

/**
 * A retry Python wrote is sent again by `again`, its bytes as written, and settled with the
 * receipt of its id and digest.
 *
 * Scenario: the file's server, with ana at `agent/ana` and bo at `agent/bo`; the fixture's
 * `server` set to that server's URL in its parsed text, and nothing else changed; ana's client
 * sends it again.
 *
 * Expected behavior:
 * - the receipt names the retry's id and digest, opening one task.
 */
test("a retry python wrote is sent again and settled", async () => {
  await server().client("ana").register("agent/ana");
  await server().client("bo").register("agent/bo");
  const retry = Retry.fromJSON(JSON.stringify({ ...written(), server: server().api }));

  const receipt = await server().client("ana").again(retry);

  assert.deepEqual([receipt.id, receipt.digest], [retry.id, retry.digest]);
  assert.equal(receipt.opened?.length, 1);
});

/**
 * A retry read from Python's JSON is written back by `toJSON` as the object Python wrote.
 *
 * Scenario: the fixture read by `Retry.fromJSON`, then written by `JSON.stringify`, which calls
 * `toJSON`.
 *
 * Expected behavior:
 * - the text written parses to the object the fixture's text does.
 */
test("a retry read from python's json is written back as python wrote it", () => {
  const retry = Retry.fromJSON(WRITTEN);

  const back: unknown = JSON.parse(JSON.stringify(retry));

  assert.deepEqual(back, written());
});
