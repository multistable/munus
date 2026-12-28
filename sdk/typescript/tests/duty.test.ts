// SPDX-License-Identifier: Apache-2.0
/**
 * A turn's duty before it attends, against a server whose clock is held, its calls read through a
 * proxy: a turn whose pull went unanswered, or that took again a task it fetched, a take whose
 * answer was lost counting, pulls again before it attends; a task those pulls list that its
 * caller was never shown is handed back, with no cursor and no attend, even by an end after one
 * that threw; each task no longer held is given up a task at a time; and a turn past its line is
 * told. What a failed pull owes is `owed.test.ts`'s.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import type { Client } from "../src/client.ts";
import { UnseenTasks, refused, unreachable, unseenTasks, unsure } from "../src/errors.ts";
import type { Shown } from "../src/wire/signalled.ts";
import { served } from "./served.ts";
import { EVERY, calls, principalOf, sent, through } from "./turns.ts";

const server = served(true);

/** Each task handed back, by its id. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's shapes as JSON gives them
function tasksOf(handed: readonly Shown[]): string[] {
  return handed.map((shown) => shown.task);
}

/** Each task handed back, with the text of its message. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's shapes as JSON gives them
function textsOf(handed: readonly Shown[]): [string, unknown][] {
  return handed.map((shown) => [shown.task, shown.message.text]);
}

/** Ana cancels `task`, made as her seat `from`. */
async function canceled(ana: Client, from: string, task: string): Promise<void> {
  await ana.act({ act: "cancel", as: { seat: from }, declared: [["task", task]] });
}

/**
 * A task the duty's pull lists that the caller was never shown is handed back, and ends only once
 * the caller has handled it.
 *
 * Scenario: bo's turn pulls the first task through a proxy that loses every answer, so the pull
 * comes to no answer; the proxy then passes answers; the turn ends, then answers what it was
 * handed, and ends again.
 *
 * Expected behavior:
 * - the first end pulls the task again and hands it back, with ana's message, making no cursor
 *   and no attend;
 * - after the answer, the second end attends, reporting no cursor, and hands back nothing.
 */
test("a task an unanswered pull fetched is handed back before any cursor or attend", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at, EVERY);
  const turn = bo.turn(at);
  try {
    await assert.rejects(turn.pull([task]), unreachable);
    proxy.lose = 0;
    const mark = proxy.bodies.length;
    const handed = await turn.end();
    const between = proxy.bodies.length;
    await turn.answer(task, "done");
    const again = await turn.end();

    assert.deepEqual(textsOf(handed), [[task, "first"]]);
    assert.deepEqual(calls(proxy.bodies.slice(mark, between)), [["pull", [task]]]);
    assert.deepEqual(again, []);
    assert.deepEqual(calls(proxy.bodies.slice(between)), [
      ["answer", [task]],
      ["attend", [turn.name]],
    ]);
  } finally {
    await proxy.close();
  }
});

/**
 * A turn whose body returns on tasks its caller was never shown throws `UnseenTasks`, the turn
 * still open.
 *
 * Scenario: bo's turn, run with a body, pulls the first task through a proxy that loses every
 * answer; the proxy then passes answers, and the body returns.
 *
 * Expected behavior:
 * - the run throws `UnseenTasks`, carrying the task and the turn, with a `why` and a `fix`;
 * - a pull in that turn is still answered.
 */
test("a turn run with a body throws UnseenTasks and stays open", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at, EVERY);
  const turn = bo.turn(at);
  let thrown: unknown;
  try {
    thrown = await turn
      .run(async () => {
        await assert.rejects(turn.pull([task]), unreachable);
        proxy.lose = 0;
      })
      .catch((error: unknown) => error);
  } finally {
    await proxy.close();
  }

  assert.ok(thrown instanceof UnseenTasks && unseenTasks(thrown));
  assert.deepEqual(tasksOf(thrown.tasks), [task]);
  assert.equal(thrown.turn, turn);
  assert.equal(thrown.kind, "unseen_tasks");
  assert.ok(thrown.why.includes(turn.name) && thrown.fix !== "");
  assert.equal(turn.ended, false);
  const holder = server().client(principalOf(at));
  assert.equal((await holder.pull(at, turn.name, [task])).turn, turn.name);
});

/**
 * A turn that gave back a task it fetched and took it again names it in a pull before `attend`.
 *
 * Scenario: bo's turn, through a proxy that loses nothing, pulls the first task, releases it,
 * takes it again, and returns.
 *
 * Expected behavior:
 * - the calls are the pull, the release, the take, a pull of that task again, the cursor through
 *   it, and the attend.
 */
test("a turn that took again a task it fetched pulls it again before it attends", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await turn.pull([task]);
      await turn.release(task);
      await turn.take(task);
    });
  } finally {
    await proxy.close();
  }

  assert.deepEqual(calls(proxy.bodies), [
    ["pull", [task]],
    ["release", [task]],
    ["take", [task]],
    ["pull", [task]],
    ["cursor", [task]],
    ["attend", [turn.name]],
  ]);
});

/**
 * A take of a fetched task whose answer was lost counts as held, and is pulled again before
 * `attend`; given back before that take, it is reported by no cursor, as the take may not have
 * landed.
 *
 * Scenario: bo's turn pulls the first task and releases it; its take of it again goes through a
 * proxy that loses every answer, so the take is left unsure; the proxy then passes answers, and
 * the body returns.
 *
 * Expected behavior:
 * - after the proxy passes answers, the calls are a pull of the task again and the attend: no
 *   cursor of the task.
 */
test("a take again whose answer was lost is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  let mark = 0;
  try {
    await turn.run(async () => {
      await turn.pull([task]);
      await turn.release(task);
      proxy.lose = EVERY;
      await assert.rejects(turn.take(task), unsure);
      proxy.lose = 0;
      mark = proxy.bodies.length;
    });
  } finally {
    await proxy.close();
  }

  assert.deepEqual(calls(proxy.bodies.slice(mark)), [
    ["pull", [task]],
    ["attend", [turn.name]],
  ]);
});

/**
 * A duty's pull refused `not_held` is made again a task at a time, giving up each refused.
 *
 * Scenario: bo's turn pulls both tasks through a proxy that loses every answer; ana then cancels
 * the first; the proxy passes answers, and the turn ends.
 *
 * Expected behavior:
 * - the end pulls both, refused; the first alone, refused; the second alone, answered;
 * - it hands back the second, which the caller was never shown.
 */
test("the duty gives up each task no longer held, a task at a time", async () => {
  const given = await sent(server());
  const { from, at, tasks } = given;
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at, EVERY);
  const turn = bo.turn(at);
  try {
    await assert.rejects(turn.pull([first, second]), unreachable);
    await canceled(given.ana, from, first);
    proxy.lose = 0;
    const mark = proxy.bodies.length;
    const handed = await turn.end();

    assert.deepEqual(calls(proxy.bodies.slice(mark)), [
      ["pull", [first, second]],
      ["pull", [first]],
      ["pull", [second]],
    ]);
    assert.deepEqual(tasksOf(handed), [second]);
  } finally {
    await proxy.close();
  }
});

/**
 * What a duty's answered pull lists stays on the turn when a later pull of the same duty comes to
 * no answer, so the next end hands it back and ends nothing unseen.
 *
 * Scenario: ana sends bo three tasks, and he takes them; his turn, through a proxy, pulls the
 * third, answered, then the first and the second, whose answer is lost; ana cancels the second;
 * the turn ends, the proxy answering the duty's pull of both, refused, and its pull of the first
 * alone, then losing every answer, so that its pull of the second alone comes to no answer; the
 * proxy then passes answers, and the turn ends again.
 *
 * Expected behavior:
 * - the first end comes to no answer, `Unreachable`;
 * - the second end pulls only the second task, refused, making no cursor and no attend, and
 *   hands back the first, with ana's message, the turn still open;
 * - the first still reads `taken`.
 */
test("what a duty listed before a pull that threw is handed back by the next end", async () => {
  const given = await sent(server(), 3, ["first", "second", "third"]);
  const { ana, from, at, tasks } = given;
  const [first = "", second = "", third = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  try {
    await turn.pull([third]);
    proxy.lose = EVERY;
    await assert.rejects(turn.pull([first, second]), unreachable);
    await canceled(given.ana, from, second);
    proxy.passing = 2;
    await assert.rejects(turn.end(), unreachable);
    proxy.lose = 0;
    const mark = proxy.bodies.length;
    const handed = await turn.end();

    const made = new Set(calls(proxy.bodies.slice(mark)).map((call) => JSON.stringify(call)));
    assert.deepEqual([...made], [JSON.stringify(["pull", [second]])]);
    assert.deepEqual(textsOf(handed), [[first, "first"]]);
    assert.equal(turn.ended, false);
    assert.equal((await ana.readTask(from, first)).task?.position, "taken");
  } finally {
    await proxy.close();
  }
});

/**
 * A turn whose duty learns it has ended is refused `turn_ended`, though an earlier end that threw
 * left something listed to hand back.
 *
 * Scenario: ana sends bo three tasks, and he takes them; his turn pulls all three through a proxy
 * that loses every answer; ana cancels the second; the turn ends, the proxy answering the duty's
 * pull of all three, refused, and its pull of the first alone, then losing every answer, so that
 * its pull of the second alone comes to no answer; the clock moves past the hour from the first
 * pull; the proxy passes answers, and the turn ends again.
 *
 * Expected behavior:
 * - the first end comes to no answer, `Unreachable`;
 * - the second is refused `turn_ended`, its last call the attend, and the turn says it has ended.
 */
test("a turn past its line after an end that threw is told turn_ended", async () => {
  const given = await sent(server(), 3, ["first", "second", "third"]);
  const { from, at, tasks } = given;
  const [, second = ""] = tasks;
  const [proxy, bo] = await through(server(), at, EVERY);
  const turn = bo.turn(at);
  try {
    await assert.rejects(turn.pull([...tasks]), unreachable);
    await canceled(given.ana, from, second);
    proxy.passing = 2;
    await assert.rejects(turn.end(), unreachable);
    await server().moved((await server().moved(0)) + 3601);
    proxy.lose = 0;
    const mark = proxy.bodies.length;
    await assert.rejects(turn.end(), (error) => refused(error, "turn_ended"));

    assert.deepEqual(calls(proxy.bodies.slice(mark)).at(-1), ["attend", [turn.name]]);
    assert.equal(turn.ended, true);
  } finally {
    await proxy.close();
  }
});

/**
 * A turn past its line whose duty owed a pull is refused `turn_ended` as it closes, as one that
 * owed nothing is.
 *
 * Scenario: bo's turn pulls the first task through a proxy that loses every answer; the clock
 * then moves past the hour from that pull; the proxy passes answers, and the body returns.
 *
 * Expected behavior:
 * - after the proxy passes answers, the calls are the pull again, refused, and the attend,
 *   refused;
 * - the run is refused `turn_ended`, and the turn says it has ended.
 */
test("a turn past its line with a pull owed is told turn_ended", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at, EVERY);
  const turn = bo.turn(at);
  let mark = 0;
  try {
    await assert.rejects(
      turn.run(async () => {
        await assert.rejects(turn.pull([task]), unreachable);
        await server().moved((await server().moved(0)) + 3601);
        proxy.lose = 0;
        mark = proxy.bodies.length;
      }),
      (error) => refused(error, "turn_ended"),
    );
  } finally {
    await proxy.close();
  }

  assert.deepEqual(calls(proxy.bodies.slice(mark)), [
    ["pull", [task]],
    ["attend", [turn.name]],
  ]);
  assert.equal(turn.ended, true);
});
