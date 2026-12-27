// SPDX-License-Identifier: Apache-2.0
/**
 * A send to a list of seats against a live server in development: the list stated first in what
 * the send declares, read by the plane as one selection, which opens a task at each of its seats
 * and whose receipt names their message, the root of the copies, with no outcome (§4.7, §13); a
 * text still one seat; each seat nobody holds, named in the receipt; a list of no seat, or that
 * names a seat twice, refused before it is sent;
 * and a list about a task refused by the plane. The Python client's `test_selections.py`, ported.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { digestOf } from "../src/digest.ts";
import type { Value } from "../src/digest.ts";
import { Refused, refused } from "../src/errors.ts";
import { named, registered, served, unattended } from "./served.ts";

const server = served();

/**
 * A list is stated first as a list and opens a task at each of its seats, its receipt naming their
 * message with no outcome; a text is stated as the one seat it names.
 *
 * Scenario: ana, bo and cy each register at their own seat; ana sends bo and cy one message as a
 * list; then she sends bo one as the text of his seat. Each says something else, so that none
 * repeats another.
 *
 * Expected behavior:
 * - each receipt's digest is the client's of the act that states the list, or the seat's text,
 *   first;
 * - the send to the two seats is answered with one message, the root of its two copies, and no
 *   outcome; the send to the one seat opens one task, admitted;
 * - bo's seat holds two tasks and cy's one.
 */
test("a list is stated first and opens a task at each seat, and a text is one seat", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const [, cy] = await registered(server(), "cy");
  const given: [string | string[], Value[]][] = [
    [[bo, cy], [[bo, cy]]],
    [bo, [bo]],
  ];

  const receipts = [];
  for (const [n, [to]] of given.entries()) {
    // oxlint-disable-next-line no-await-in-loop -- each send after the one before, as Python's
    receipts.push(await ana.send(from, to, `status ${n}?`));
  }

  for (const [n, receipt] of receipts.entries()) {
    const declared = given[n]?.[1] ?? [];
    const act = { act: "send", as: { seat: from }, declared, content: `status ${n}?` };
    // oxlint-disable-next-line no-await-in-loop -- each digest beside its receipt
    assert.equal(receipt.digest, await digestOf({ id: receipt.id, ...act }));
  }
  assert.deepEqual(
    receipts.map((receipt) => [receipt.opened.map((fact) => fact.kind), receipt.outcome]),
    [
      [["message"], undefined],
      [["task"], "admitted"],
    ],
  );
  assert.deepEqual([await unattended(server(), bo), await unattended(server(), cy)], ["2", "1"]);
});

/**
 * A receipt names in `unheld` each seat of the send that nobody holds, and says nothing of one that
 * somebody holds; the same send made again names them as they stand then.
 *
 * Scenario: ana and bo each register at their own seat; ana sends one message to a list of a seat
 * nobody holds, bo's and another nobody holds; then the same send again under its id, once the
 * first of them is registered at; then she sends bo one.
 *
 * Expected behavior:
 * - the first receipt's `unheld` is the two seats nobody holds, in the list's order;
 * - the second's is the other alone;
 * - the last has none.
 */
test("a receipt names each seat nobody holds, as it stands when the send is answered", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const [cy, dee] = [named("cy"), `agent/${named("dee")}`];
  const to = [`agent/${cy}`, bo, dee];

  const first = await ana.send(from, to, "status?");
  await server().client(cy).register(`agent/${cy}`);
  const again = await ana.send(from, to, "status?", { id: first.id });
  const held = await ana.send(from, bo, "and you?");

  assert.deepEqual(first.unheld, [`agent/${cy}`, dee]);
  assert.deepEqual([again.opened, again.unheld], [first.opened, [dee]]);
  assert.equal(held.unheld, undefined);
});

/**
 * A list that names no seat, and one that names a seat twice, each throw the plane's refusal
 * before anything is sent.
 *
 * Scenario: ana, bo and cy each register at their own seat; ana sends one message to an empty
 * list, then another to bo's seat twice, then one to the list of bo, cy, cy and bo.
 *
 * Expected behavior:
 * - the first throws `Refused`, the registry's `empty_selection`, with no detail, and the others
 *   its `selection_repeats`, whose `address` is the seat whose second mention comes first, bo's
 *   then cy's; none has a status;
 * - bo's seat and cy's are served nothing.
 */
test("a list of no seat or that names a seat twice is refused before it is sent", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const [, cy] = await registered(server(), "cy");
  const lists = [[], [bo, bo], [bo, cy, cy, bo]];

  const raised = [];
  for (const to of lists) {
    // oxlint-disable-next-line no-await-in-loop -- each refused alone
    const error: unknown = await ana.send(from, to, "status?").catch((thrown: unknown) => thrown);
    raised.push(
      error instanceof Refused ? [error.reason, error.details, error.status] : String(error),
    );
  }

  assert.deepEqual(raised, [
    ["empty_selection", {}, undefined],
    ["selection_repeats", { address: bo }, undefined],
    ["selection_repeats", { address: cy }, undefined],
  ]);
  assert.deepEqual([await unattended(server(), bo), await unattended(server(), cy)], ["0", "0"]);
});

/**
 * A list beside the task it is about is sent, and the plane refuses it.
 *
 * Scenario: ana, bo and cy each register at their own seat; ana sends one message to bo and cy,
 * as a list, about the task `task-9`.
 *
 * Expected behavior:
 * - it throws `Refused`, the registry's `about_on_a_selection`, with the status 409 of an act the
 *   plane refused;
 * - neither seat is served anything.
 */
test("a list about a task is refused by the plane", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, bo] = await registered(server(), "bo");
  const [, cy] = await registered(server(), "cy");

  const error: unknown = await ana
    .send(from, [bo, cy], "status?", { about: "task-9" })
    .catch((thrown: unknown) => thrown);

  assert.ok(refused(error, "about_on_a_selection"), String(error));
  assert.equal(error.status, 409);
  assert.deepEqual([await unattended(server(), bo), await unattended(server(), cy)], ["0", "0"]);
});
