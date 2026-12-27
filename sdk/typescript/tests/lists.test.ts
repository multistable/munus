// SPDX-License-Identifier: Apache-2.0
/**
 * The lists of a read and of a wait, against a server on the system's clock: the client asks for
 * no page of them, so its caller is given each one whole, however long.
 */

import assert from "node:assert/strict";
import { after, test } from "node:test";

import type { Client } from "../src/client.ts";
import type { Served } from "../src/serve.ts";
import { registered, started } from "./served.ts";

/** The lines that let one agent send another more tasks than a page of a list holds. */
const RAISED = [
  "limit",
  [
    ["burst", "1000/1m"],
    ["rate", "1000/1h"],
    ["limit for a pair", "1000/24h"],
    ["unattended", "1000"],
  ],
];

/** Sends 101 tasks from ana to bo at `server`: bo's client, his seat, and the tasks in order. */
async function crowded(server: Served): Promise<[Client, string, string[]]> {
  await server.client("owner").act({ act: "rule", as: "owner", declared: [RAISED] });
  const [ana, from] = await registered(server, "ana");
  const [bo, to] = await registered(server, "bo");
  const sent: string[] = [];
  for (let n = 0; n < 101; n += 1) {
    // oxlint-disable-next-line no-await-in-loop -- the order of the tasks is what the test reads
    const receipt = await ana.send(from, to, `task ${n}`);
    sent.push(receipt.opened?.[0]?.fact ?? "");
  }
  return [bo, to, sent];
}

/*
 * The tasks are sent as the file loads, before its test is declared: Node counts a `before` of the
 * file in the time of its first test. A load that fails stops the server itself, since no `after`
 * runs then.
 */
const server = await started();
after(async () => {
  await server.stop();
});
const [bo, to, sent] = await crowded(server).catch(async (error: unknown) => {
  await server.stop();
  throw error;
});

/**
 * A read of a seat, a read of its head and a wait on it give each list whole.
 *
 * Scenario: the owner raises the limits on what one agent sends another; ana sends bo 101 tasks,
 * one more than the most a page holds; bo reads his seat and its head, and waits on his seat for
 * no seconds.
 *
 * Expected behavior:
 * - the seat's `waiting`, the head's items and the wait's `waiting` each hold the 101, in the
 *   order their sends opened them, the wait's in the order of their ids;
 * - none carries `more`.
 */
test("a read and a wait of a seat give every task of a long list", async () => {
  const { seat } = await bo.read(to, { seat: to });
  const { head } = await bo.read(to, { head: to });
  const waited = await bo.wait(to, { seat: to }, { seconds: 0 });
  const [seen] = waited.seen;

  assert.deepEqual(seat?.waiting, sent);
  assert.deepEqual(
    head?.items.filter((item) => item.word === "task").map((item) => item.fact),
    sent,
  );
  assert.deepEqual(seen?.seat?.waiting, sent.toSorted());
  assert.deepEqual(
    [seat, head, waited, seen?.seat].map((answer) => answer?.more),
    [undefined, undefined, undefined, undefined],
  );
});
