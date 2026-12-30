// SPDX-License-Identifier: Apache-2.0
/**
 * The parent a send names, one of the tasks its turn fetched (§10), against a server whose clock is
 * held: by `Client.send`, beside the turn it names, and refused as the plane refuses it; and by a
 * turn's own `send`, which names the turn by itself once a pull of it has been answered, and says
 * `turn: none` until then. The Python client's `test_parents.py`, ported.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { refused, unreachable } from "../src/errors.ts";
import type { Receipt } from "../src/wire/receipt.ts";
import { served } from "./served.ts";
import { EVERY, principalOf, sent, through } from "./turns.ts";

const server = served(true);

/** What each `send` among the bodies a proxy passed states, in order. */
function stated(bodies: readonly string[]): unknown[] {
  return bodies
    .map((body): unknown => JSON.parse(body))
    .filter(
      (shape): shape is { readonly declared: unknown } =>
        typeof shape === "object" && shape !== null && Reflect.get(shape, "act") === "send",
    )
    .map((send) => send.declared);
}

/** The kinds of what each receipt says its act opened. */
function kindsOf(receipts: readonly Receipt[]): string[][] {
  return receipts.map((receipt) => receipt.opened.map((fact) => fact.kind));
}

/**
 * A send names the task it is for among those its turn fetched, to one seat or to a list, and the
 * plane refuses one that names none, one the turn did not fetch, or one with no turn.
 *
 * Scenario: bo holds three tasks of ana's, and his turn `u` fetched the first two. He sends to a
 * seat he has sent nothing, and to a list of it and another, each in `u` with the second task as
 * its parent; then to the seat three times more: in `u` with no parent, in `u` with the third task,
 * and with the first task and no turn.
 *
 * Expected behavior:
 * - the send to the seat opens one task, and the one to the list one message;
 * - the next three are refused `parent_unnamed`, `not_fetched` and `parent_without_turn`.
 */
test("a send names as its parent a task its turn fetched", async () => {
  const { at, tasks } = await sent(server(), 3, ["first", "second", "third"]);
  const [first = "", second = "", third = ""] = tasks;
  const bo = server().client(principalOf(at));
  await bo.pull(at, "u", [first, second]);
  const [cy, dee] = [`${at}-cy`, `${at}-dee`];

  const one = await bo.send(at, cy, "one", { turn: "u", parent: second });
  const both = await bo.send(at, [cy, dee], "both", { turn: "u", parent: second });

  assert.deepEqual(kindsOf([one, both]), [["task"], ["message"]]);
  await assert.rejects(bo.send(at, cy, "unnamed", { turn: "u" }), (error) =>
    refused(error, "parent_unnamed"),
  );
  await assert.rejects(bo.send(at, cy, "unfetched", { turn: "u", parent: third }), (error) =>
    refused(error, "not_fetched"),
  );
  await assert.rejects(bo.send(at, cy, "turnless", { parent: first }), (error) =>
    refused(error, "parent_without_turn"),
  );
});

/**
 * A turn's own `send` names the turn by itself, and takes what `Client.send` takes, the parent
 * among it.
 *
 * Scenario: bo's turn, through a proxy that loses nothing, pulls both of his tasks; in it he sends
 * to a seat he has sent nothing: with no parent, then with the second task as its parent; and then
 * to ana about the first task, which she sent him, held to joining it.
 *
 * Expected behavior:
 * - the first is refused `parent_unnamed`, the second opens a task, and the third one message;
 * - each states the turn's name as its turn, and the second the parent, as a task by its id.
 */
test("a turn's send names the turn by itself, and the parent it is given", async () => {
  const { from, at, tasks } = await sent(server());
  const [task = "", other = ""] = tasks;
  const cy = `${at}-cy`;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  const receipts: Receipt[] = [];
  try {
    await turn.run(async () => {
      await turn.pull([task, other]);
      await assert.rejects(turn.send(cy, "unnamed"), (error) => refused(error, "parent_unnamed"));
      const named = await turn.send(cy, "named", { parent: other });
      const joined = await turn.send(from, "which one?", { about: task, joins: true });
      receipts.push(named, joined);
    });
  } finally {
    await proxy.close();
  }

  assert.deepEqual(kindsOf(receipts), [["task"], ["message"]]);
  assert.deepEqual(stated(proxy.bodies), [
    [cy, ["turn", turn.name]],
    [cy, ["parent", ["task", other]], ["turn", turn.name]],
    [from, ["about", ["task", task]], ["joins", true], ["turn", turn.name]],
  ]);
});

/**
 * A turn that no answered pull has opened cannot be named, so its `send` says `turn: none`.
 *
 * Scenario: bo's turn sends to a seat before any pull; pulls the first task through a proxy that
 * loses every answer, so the pull comes to no answer; sends again once the proxy passes answers;
 * pulls the task again, which is answered; and sends once more.
 *
 * Expected behavior:
 * - the first two sends state `none` as their turn, and the third the turn's name;
 * - each opens a task.
 */
test("a turn sends under no turn until a pull of it is answered", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const cy = `${at}-cy`;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  const receipts: Receipt[] = [];
  try {
    await turn.run(async () => {
      receipts.push(await turn.send(cy, "before"));
      proxy.lose = EVERY;
      await assert.rejects(turn.pull([task]), unreachable);
      proxy.lose = 0;
      receipts.push(await turn.send(cy, "unanswered"));
      await turn.pull([task]);
      receipts.push(await turn.send(cy, "opened"));
    });
  } finally {
    await proxy.close();
  }

  assert.deepEqual(
    stated(proxy.bodies),
    ["none", "none", turn.name].map((named) => [cy, ["turn", named]]),
  );
  assert.deepEqual(kindsOf(receipts), [["task"], ["task"], ["task"]]);
});
