// SPDX-License-Identifier: Apache-2.0
/**
 * How a runtime's turn ends, against a server whose clock is held: it reports a cursor for each
 * task its caller was shown, but for one it answered, refused or gave back itself, or may have, then
 * attends, so that a task shown and left unanswered is completed by attention, whatever the order it
 * was shown in and whatever became of the one shown last, and one never shown, or given back and
 * taken by another, is not; a task a refused pull named is never fetched by the end; a turn whose body throws
 * is left to end unfinished; and a turn past its line is told.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { refused, unsure } from "../src/errors.ts";
import type { Retry } from "../src/retry.ts";
import { served } from "./served.ts";
import { EVERY, calls, principalOf, sent, through } from "./turns.ts";

const server = served(true);

/**
 * A turn whose body returns reports a cursor for what it showed and did not answer, then attends.
 *
 * Scenario: bo's turn at his seat, through a proxy that loses nothing, pulls both tasks, answers
 * the first, and returns; then bo pulls in that turn again.
 *
 * Expected behavior:
 * - the calls are the pull, the answer, the second task's cursor, and the attend;
 * - the pull showed ana's first message, and the first task reads completed by its answer;
 * - the pull after the turn is refused `turn_ended`.
 */
test("a turn pulls, answers, and ends by its cursor and attend", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [task = "", other = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  let text: unknown;
  try {
    await turn.run(async () => {
      const kept = await turn.pull([task, other]);
      text = kept.shown[0]?.message.text;
      await turn.answer(task, "done");
    });
  } finally {
    await proxy.close();
  }
  const seen = (await ana.readTask(from, task)).task;

  assert.deepEqual(calls(proxy.bodies), [
    ["pull", [task, other]],
    ["answer", [task]],
    ["cursor", [other]],
    ["attend", [turn.name]],
  ]);
  assert.equal(text, "first");
  assert.deepEqual([seen?.ending, seen?.detail], ["completed", "answer"]);
  await assert.rejects(server().client(principalOf(at)).pull(at, turn.name, [task]), (error) =>
    refused(error, "turn_ended"),
  );
});

/**
 * A task a turn showed its caller and that nothing else ended is completed by the attend.
 *
 * Scenario: bo's turn at his seat pulls the first task and returns, answering nothing; ana waits
 * on each task for no seconds.
 *
 * Expected behavior:
 * - the first task has ended, completed by attention;
 * - the second, which no pull fetched, is still `taken`.
 */
test("a task a turn showed and left unanswered is completed by attention", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const bo = server().client(principalOf(at));

  await bo.turn(at).run(async (turn) => {
    await turn.pull([first]);
  });
  const waited = [
    await ana.waitTask(from, first, { seconds: 0 }),
    await ana.waitTask(from, second, { seconds: 0 }),
  ];

  const [ended, kept] = waited.map((each) => each.seen[0]?.task);
  assert.deepEqual(
    [waited[0]?.waited, ended?.ending, ended?.detail],
    ["ended", "completed", "attention"],
  );
  assert.deepEqual([waited[1]?.waited, kept?.position], ["not_ended", "taken"]);
});

/**
 * A task a turn showed is completed by its attend though a task before it on the seat's head was
 * shown after it.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy that loses
 * nothing, pulls the second, then the first, and returns, answering nothing.
 *
 * Expected behavior:
 * - both read completed by attention, and the turn carries nothing;
 * - the turn ends by a cursor for each, in the order shown, then its attend.
 */
test("tasks shown out of the head's order all end with their turn", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await turn.pull([second]);
      await turn.pull([first]);
    });
    const carry = await turn.carried();
    const ended = [
      (await ana.readTask(from, first)).task,
      (await ana.readTask(from, second)).task,
    ].map((task) => [task?.position, task?.ending, task?.detail]);

    assert.deepEqual(ended, [
      ["closed", "completed", "attention"],
      ["closed", "completed", "attention"],
    ]);
    assert.deepEqual(carry, []);
    assert.deepEqual(calls(proxy.bodies).slice(2, 5), [
      ["cursor", [second]],
      ["cursor", [first]],
      ["attend", [turn.name]],
    ]);
  } finally {
    await proxy.close();
  }
});

/**
 * A task a turn showed is completed by its attend though the task shown last was answered.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his turn pulls both, answers the second, and
 * returns.
 *
 * Expected behavior:
 * - the first reads completed by attention, the second by its answer, and the turn carries nothing.
 */
test("a task shown before one that was answered ends with its turn", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const turn = server().client(principalOf(at)).turn(at);

  await turn.run(async () => {
    await turn.pull([first, second]);
    await turn.answer(second, "done");
  });
  const carry = await turn.carried();
  const ended = [
    (await ana.readTask(from, first)).task,
    (await ana.readTask(from, second)).task,
  ].map((task) => [task?.position, task?.ending, task?.detail]);

  assert.deepEqual(ended, [
    ["closed", "completed", "attention"],
    ["closed", "completed", "answer"],
  ]);
  assert.deepEqual(carry, []);
});

/**
 * A task a turn gave back is not ended by its attend, so the answer of the replica that took it
 * since reaches its sender; and the turn reports no cursor for what it gave back or answered.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy that loses
 * nothing, pulls both, gives the first back and answers the second; a replica of his joins,
 * presenting incarnation 1, takes the first and pulls it into a turn of its own; bo's turn returns;
 * the replica then answers the first, and ana waits on it.
 *
 * Expected behavior:
 * - after bo's turn, the first still reads `taken`;
 * - ana's wait has ended, with the replica's answer;
 * - bo's turn ends by its attend alone.
 */
test("a task a turn gave back and a replica took stays the replica's", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const replica = server().client(principalOf(at));
  await replica.register(at, { incarnation: "1" });
  const other = replica.turn(at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await turn.pull([first, second]);
      await turn.release(first);
      await turn.answer(second, "done");
      await other.take(first);
      await other.pull([first]);
    });
  } finally {
    await proxy.close();
  }
  const found = (await ana.readTask(from, first)).task?.position;
  if (found === "taken") {
    await other.answer(first, "the real answer");
  }
  const waited = await ana.waitTask(from, first, { seconds: 0 });

  assert.equal(found, "taken");
  assert.deepEqual([waited.waited, waited.answer?.text], ["ended", "the real answer"]);
  assert.deepEqual(calls(proxy.bodies).slice(3), [["attend", [turn.name]]]);
});

/**
 * What becomes of a task that bo's turn gave back, the proxy losing every answer, and that a
 * replica of his, presenting incarnation 1, then took into a turn of its own: the task's place once
 * bo's turn, which tries to take the task again where `again` is true, the proxy losing that too,
 * has answered another and returned; and what ana's wait on it gives once the replica answered it.
 */
async function afterLostGiveBack(again: boolean): Promise<unknown[]> {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const replica = server().client(principalOf(at));
  await replica.register(at, { incarnation: "1" });
  const other = replica.turn(at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await turn.pull([first, second]);
      proxy.lose = EVERY;
      await assert.rejects(turn.release(first), unsure);
      await other.take(first);
      await other.pull([first]);
      if (again) {
        await assert.rejects(turn.take(first), unsure);
      }
      proxy.lose = 0;
      await turn.answer(second, "done");
    });
  } finally {
    await proxy.close();
  }
  const found = (await ana.readTask(from, first)).task?.position;
  if (found === "taken") {
    await other.answer(first, "the real answer");
  }
  const waited = await ana.waitTask(from, first, { seconds: 0 });
  return [found, waited.waited, waited.answer?.text];
}

/**
 * A task whose give-back by the turn came to no answer is not ended by its attend, so the answer
 * of the replica that took it since reaches its sender.
 *
 * Scenario: bo's turn pulls two tasks and gives the first back, its every answer lost; a replica of
 * his takes the first and pulls it into a turn of its own; bo's turn answers the second and
 * returns; the replica then answers the first, and ana waits on it.
 *
 * Expected behavior:
 * - the give-back throws `Unsure`;
 * - after bo's turn, the first still reads `taken`;
 * - ana's wait has ended, with the replica's answer.
 */
test("a task a turn may have given back stays the replica's that took it", async () => {
  assert.deepEqual(await afterLostGiveBack(false), ["taken", "ended", "the real answer"]);
});

/**
 * A take of it that comes to no answer either does not make the task the turn's again.
 *
 * Scenario: as above, but that bo's turn tries to take the first again once the replica has it,
 * the proxy losing every answer of that take too.
 *
 * Expected behavior:
 * - the give-back and the take each throw `Unsure`;
 * - after bo's turn, the first still reads `taken`, and ana's wait has the replica's answer.
 */
test("a task a turn may have given back stays so where its take again is lost", async () => {
  assert.deepEqual(await afterLostGiveBack(true), ["taken", "ended", "the real answer"]);
});

/**
 * A task the turn gave back, and whose take again came to no answer, is not ended by its attend,
 * so the answer of the replica that took it since reaches its sender.
 *
 * Scenario: bo's turn, through a proxy that loses nothing yet, pulls two tasks and gives the first
 * back; a replica of his takes the first and pulls it into a turn of its own; bo's turn then tries
 * to take the first again, the proxy losing every answer of that; it answers the second and
 * returns; the replica then answers the first, and ana waits on it.
 *
 * Expected behavior:
 * - the take throws `Unsure`;
 * - after bo's turn, the first still reads `taken`;
 * - ana's wait has ended, with the replica's answer.
 */
test("a task a turn gave back stays the replica's where its take again is lost", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const replica = server().client(principalOf(at));
  await replica.register(at, { incarnation: "1" });
  const other = replica.turn(at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await turn.pull([first, second]);
      await turn.release(first);
      await other.take(first);
      await other.pull([first]);
      proxy.lose = EVERY;
      await assert.rejects(turn.take(first), unsure);
      proxy.lose = 0;
      await turn.answer(second, "done");
    });
  } finally {
    await proxy.close();
  }
  const found = (await ana.readTask(from, first)).task?.position;
  if (found === "taken") {
    await other.answer(first, "the real answer");
  }
  const waited = await ana.waitTask(from, first, { seconds: 0 });

  assert.deepEqual(
    [found, waited.waited, waited.answer?.text],
    ["taken", "ended", "the real answer"],
  );
});

/**
 * A task whose answer came to no answer is not ended for attention by the turn's attend, so that
 * answer, sent again, still completes it.
 *
 * Scenario: ana sends bo a task, and he takes it; his turn, through a proxy that closes the
 * connection of each call carrying his answer, passed on to nothing, pulls the task, answers it and
 * returns; the proxy then passes every call, and bo sends the answer again under its id.
 *
 * Expected behavior:
 * - the answer throws `Unsure`, and after the turn the task still reads `taken`, and is carried;
 * - sent again, the answer completes it.
 */
test("an answer that never arrived still lands after its turn", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  let retry: Retry | undefined;
  let carried: string[] = [];
  let found: string | undefined;
  try {
    await turn.run(async () => {
      await turn.pull([task]);
      proxy.refuses = ["the real answer"];
      await assert.rejects(turn.answer(task, "the real answer"), (error) => {
        retry = unsure(error) ? error.retry : undefined;
        return retry !== undefined;
      });
    });
    carried = await turn.carried();
    found = (await ana.readTask(from, task)).task?.position;
    proxy.refuses = [];
    if (found === "taken" && retry !== undefined) {
      await bo.again(retry);
    }
  } finally {
    await proxy.close();
  }
  const seen = (await ana.readTask(from, task)).task;

  assert.deepEqual([found, carried], ["taken", [task]]);
  assert.deepEqual([seen?.ending, seen?.detail], ["completed", "answer"]);
});

/**
 * A task whose give-back came to no answer is the turn's again once it takes it again, and is
 * reported.
 *
 * Scenario: ana sends bo a task, and he takes it; his turn, through a proxy that loses every answer
 * of the give-back, pulls the task, gives it back, takes it again and returns.
 *
 * Expected behavior:
 * - after the turn, the task has completed, for attention.
 */
test("a task taken again after a lost give-back ends with its turn", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await turn.pull([task]);
      proxy.lose = EVERY;
      await assert.rejects(turn.release(task), unsure);
      proxy.lose = 0;
      await turn.take(task);
    });
  } finally {
    await proxy.close();
  }
  const seen = (await ana.readTask(from, task)).task;

  assert.deepEqual([seen?.ending, seen?.detail], ["completed", "attention"]);
});

/**
 * A pull refused `not_held` fetched nothing, so a task it named and the turn then took is not
 * taken again, and the end neither pulls nor ends it.
 *
 * Scenario: bo holds the first task, not the second; his turn, through a proxy that loses
 * nothing, pulls both and is refused `not_held`; it takes the second to keep for later, pulls the
 * first, and returns.
 *
 * Expected behavior:
 * - the calls are the refused pull, the take, the pull of the first, its cursor, and the attend:
 *   no pull of the second;
 * - the first reads completed by attention; the second is still `taken`.
 */
test("a task a refused pull named, then taken, is never fetched by the end", async () => {
  const { ana, from, at, tasks } = await sent(server(), 1);
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  try {
    await turn.run(async () => {
      await assert.rejects(turn.pull([first, second]), (error) => refused(error, "not_held"));
      await turn.take(second);
      await turn.pull([first]);
    });
  } finally {
    await proxy.close();
  }
  const ended = (await ana.readTask(from, first)).task;
  const kept = (await ana.readTask(from, second)).task;

  assert.deepEqual(calls(proxy.bodies), [
    ["pull", [first, second]],
    ["take", [second]],
    ["pull", [first]],
    ["cursor", [first]],
    ["attend", [turn.name]],
  ]);
  assert.deepEqual([ended?.ending, ended?.detail], ["completed", "attention"]);
  assert.equal(kept?.position, "taken");
});

/**
 * A turn whose body throws is left open, to end unfinished at its line.
 *
 * Scenario: bo's turn at his seat pulls the first task, then its body throws.
 *
 * Expected behavior:
 * - that very error reaches the caller;
 * - a pull in that turn is still answered, so no `attend` ended it;
 * - the task still reads `taken`.
 */
test("a turn whose body throws neither pulls again nor attends", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const bo = server().client(principalOf(at));
  const turn = bo.turn(at);
  const failed = new Error("the runtime failed");

  await assert.rejects(
    turn.run(async () => {
      await turn.pull([task]);
      throw failed;
    }),
    (error) => error === failed,
  );

  assert.equal((await bo.pull(at, turn.name, [task])).turn, turn.name);
  assert.equal((await ana.readTask(from, task)).task?.position, "taken");
});

/**
 * A turn whose body ran past its line of an hour, owing nothing, is refused `turn_ended` as it
 * closes, as one that owed a pull is.
 *
 * Scenario: bo's turn at his seat pulls the first task; the clock moves past the hour from that
 * pull; the body returns.
 *
 * Expected behavior:
 * - the turn's close is refused `turn_ended`, and the turn says it has ended.
 */
test("a turn past its line with nothing owed is told turn_ended", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const turn = server().client(principalOf(at)).turn(at);

  await assert.rejects(
    turn.run(async () => {
      await turn.pull([task]);
      await server().moved((await server().moved(0)) + 3601);
    }),
    (error) => refused(error, "turn_ended"),
  );

  assert.equal(turn.ended, true);
});
