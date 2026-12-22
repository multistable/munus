// SPDX-License-Identifier: Apache-2.0
/**
 * The plane's refusals, live: each is a `Refused` holding the wire's problem field by field, which
 * `refused(error, reason)` branches on; and a call whose token the server does not take is
 * `Unauthenticated`.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { refused, unauthenticated } from "../src/errors.ts";
import { REASONS } from "../src/reasons.ts";
import { named, registered, served } from "./served.ts";

const server = served();

/** A token of the development form that the server never issued. */
function unissued(): string {
  return `dev_${"0".repeat(32)}`;
}

/**
 * An act made as a seat its principal does not attend is refused `not_holder`, with its fix.
 *
 * Scenario: ana, who registered nowhere, sends as `agent/nobody-here`.
 *
 * Expected behavior:
 * - it is refused `not_holder`, of the code `refused`, status 409, with the registry's fix.
 */
test("an act as a seat its principal does not attend is refused not_holder", async () => {
  const ana = server().client(named("ana"));

  const error = await ana
    .send("agent/nobody-here", "agent/bo", "hi")
    .catch((thrown: unknown) => thrown);

  assert.ok(refused(error, "not_holder"));
  assert.deepEqual([error.code, error.status], ["refused", 409]);
  assert.equal(error.fix, REASONS["not_holder"]?.fix);
});

/**
 * A take of a seat of a role the space does not declare is refused `undeclared`, naming the
 * declared roles nearest the one it gave.
 *
 * Scenario: a principal registers at `agents/x`, a role the owner never declared, beside `agent`.
 *
 * Expected behavior:
 * - it is refused `undeclared`, whose details' `nearest` names `agent`.
 */
test("a take of a seat of a role not declared is refused undeclared, with the nearest", async () => {
  const who = server().client(named("who"));

  const error = await who.register("agents/x").catch((thrown: unknown) => thrown);

  assert.ok(refused(error, "undeclared"));
  const nearest = error.details["nearest"];
  assert.ok(Array.isArray(nearest) && nearest.includes("agent"), JSON.stringify(nearest));
});

/**
 * A take of a task that has already ended is refused `closed`.
 *
 * Scenario: ana sends bo a task; bo takes it and answers it; bo takes it again.
 *
 * Expected behavior:
 * - the second take is refused `closed`.
 */
test("a take of a task that has ended is refused closed", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  const task = (await ana.send(from, to, "status?")).opened[0]?.fact ?? "";
  await bo.take(to, task);
  await bo.answer(to, task, "done");

  await assert.rejects(bo.take(to, task), (error: unknown) => refused(error, "closed"));
});

/**
 * A call whose token the server does not take is `Unauthenticated`, and no refusal of the plane.
 *
 * Scenario: a client of the server whose token callable gives a token of another server; it reads
 * a task.
 *
 * Expected behavior:
 * - the read fails `Unauthenticated`, which `refused` does not know.
 */
test("a call with a token the server does not take is unauthenticated", async () => {
  const stranger = new Client({ server: server().api, token: unissued, principal: "ana" });

  const error = await stranger.readTask("agent/ana", "task-1").catch((thrown: unknown) => thrown);

  assert.ok(unauthenticated(error));
  assert.ok(!refused(error));
});
