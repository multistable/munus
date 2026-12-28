// SPDX-License-Identifier: Apache-2.0
/**
 * What each failure of the client's own says to do next, `fix`: the words of the table every
 * client that has them reads. A refusal is left out, as its `fix` is the server's.
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import * as errors from "../src/errors.ts";
import { Retry } from "../src/retry.ts";

/** The field `key` of `value` where it is a JSON object, else none. */
function field(value: unknown, key: string): unknown {
  return typeof value === "object" && value !== null ? Reflect.get(value, key) : undefined;
}

/** The table of the failures, which the Python client's test reads too. */
const TABLE: unknown = JSON.parse(
  readFileSync(
    join(import.meta.dirname, "..", "..", "..", "crates", "wire", "fixtures", "failures.json"),
    "utf8",
  ),
);

/** Its rows: each failure's kind, and what this client says to do next on it. */
const ROWS: readonly (readonly [unknown, unknown])[] = [field(TABLE, "failures")]
  .flat()
  .map((row) => [
    field(row, "failure"),
    field(row, "fix") ?? field(field(row, "fix_in"), "typescript"),
  ]);

/** A retry of an act, as an act left unsure hands it back. */
const RETRY = new Retry({
  server: "http://127.0.0.1:7117",
  space: "dev",
  principal: "ana",
  id: "c-1",
  digest: "sha256:00",
  body: "{}",
});

/**
 * Each failure of the client's own says what to do next in its row's words, and none has no row.
 *
 * Scenario: an error of each class the package makes from `MunusError` that is no refusal: an act
 * left unsure, a token refused twice, an answer of another shape, a call that came to no answer, a
 * server not trusted, a turn's end that found tasks not shown, and a door's refusal of a bell and
 * of a call. `Refused` is left out by name.
 *
 * Expected behavior:
 * - the errors are of every such class, and their kinds are the table's rows, each named once;
 * - each one's `fix` is its row's, this client's own where the row gives one for each client.
 */
test("each failure of the client's own says what to do next as the table does", () => {
  const turn = new Client({ server: "http://127.0.0.1:7117", token: () => "" }).turn("agent/bo");
  const made: readonly errors.MunusError[] = [
    new errors.Unsure(RETRY, "no whole answer"),
    new errors.Unauthenticated("the server did not take the call's token, read twice"),
    new errors.NotTheShape(404, "<html>"),
    new errors.Unreachable("no connection"),
    new errors.Untrusted("the server's certificate is not one this client trusts for its host"),
    new errors.UnseenTasks(turn, []),
    new errors.DoorRefused("bell", "unsigned", "the bell's token is not one this door lets in"),
    new errors.DoorRefused("call", "stale", "the time to answer the call has passed"),
  ];

  const said = made.map((error) => [error.kind, error.fix]);

  const own = Object.values(errors).filter(
    (one) => "prototype" in one && one.prototype instanceof errors.MunusError,
  );
  assert.deepEqual(
    new Set([...made.map((error) => error.constructor), errors.Refused]),
    new Set<unknown>(own),
  );
  const kinds = ROWS.map(([kind]) => kind);
  assert.deepEqual(new Set(kinds), new Set(made.map((error) => error.kind)));
  assert.equal(new Set(kinds).size, kinds.length);
  const rows = new Map(ROWS);
  assert.deepEqual(
    said,
    made.map((error) => [error.kind, rows.get(error.kind)]),
  );
});
