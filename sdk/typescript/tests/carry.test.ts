// SPDX-License-Identifier: Apache-2.0
/**
 * A turn's carry across turns, against a server whose clock is held, its calls read through a
 * proxy: a task shown whose report came to no answer, or that the seat took on, stays held when its
 * turn ends, and the next turn, taking the carry, shows it again before its attend; a carried task
 * that has since ended, or was given back, is given up with nothing thrown. A turn whose attend's
 * answers were lost ends by that attend alone, settled through its client's `again`, whatever an
 * earlier one threw, or at its next end where another client settled it, and then carries as after
 * a clean end, its client keeping nothing of it; and only a turn no pull opened ends quietly where
 * the plane does not know it. A task still owed when its turn ends is carried, and a task whose
 * read is refused stays.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { refused, unsure } from "../src/errors.ts";
import type { Unsure } from "../src/errors.ts";
import type { Turn } from "../src/turn.ts";
import type { Shown } from "../src/wire/signalled.ts";
import type { Proxy } from "./proxy.ts";
import { answered } from "./proxy.ts";
import { served } from "./served.ts";
import { EVERY, beside, calls, sent, through } from "./turns.ts";

const server = served(true);

/** Each task handed back, with the text of its message. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's shapes as JSON gives them
function textsOf(handed: readonly Shown[]): [string, unknown][] {
  return handed.map((shown) => [shown.task, shown.message.text]);
}

/** The `Unsure` that `turn`'s end throws, its every answer lost through `proxy`, which then passes answers again. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the proxy is set to lose, then to pass
async function unsureEnd(proxy: Proxy, turn: Turn): Promise<Unsure> {
  proxy.lose = EVERY;
  const thrown = await turn.end().then(
    () => null,
    (error: unknown) => error,
  );
  proxy.lose = 0;
  if (!unsure(thrown)) {
    throw new assert.AssertionError({ message: `the end was not unsure: ${String(thrown)}` });
  }
  return thrown;
}

/**
 * A turn's end stops reporting at the first report that comes to no answer, and attends: what it
 * did not report stays held, and the next turn, taking the carry, hands it back shown before its
 * cursors and attend end it.
 *
 * Scenario: ana sends bo three tasks, and he takes them; his first turn, through a proxy that
 * closes the connection of each cursor of the second, pulls the three, and returns, answering
 * nothing; the proxy then passes every call, and a second turn at his seat takes the first's
 * carry, ends, then ends again.
 *
 * Expected behavior:
 * - the first turn ends by the first's cursor, the second's, tried until the client's deadline, and
 *   its attend: no cursor of the third;
 * - after it, the first task reads completed by attention, the others `taken`, and the carry names
 *   the two;
 * - the second turn's first end pulls the two and hands them back, with ana's messages, making no
 *   cursor and no attend, and the turn, still open, carries nothing;
 * - its second end reports a cursor for each and attends; the two read completed by attention, and
 *   that turn carries nothing.
 */
test("a task whose report got no answer is carried, and ends at the next turn's close", async () => {
  const { ana, from, at, tasks } = await sent(server(), 3, ["first", "second", "third"]);
  const [first = "", second = "", third = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  proxy.refuses = ['"cursor"', `"${second}"`];
  try {
    const before = bo.turn(at);
    await before.run(async () => {
      await before.pull([first, second, third]);
    });
    const ending = calls(proxy.bodies.slice(1));
    proxy.refuses = [];
    const found = [
      (await ana.readTask(from, first)).task?.detail,
      (await ana.readTask(from, second)).task?.position,
      (await ana.readTask(from, third)).task?.position,
    ];
    const carry = await before.carried();
    const after = bo.turn(at, { carry });
    const mark = proxy.bodies.length;
    const handed = await after.end();
    const between = proxy.bodies.length;
    const unended = await after.carried();
    const again = await after.end();
    const last = proxy.bodies.length;
    const left = await after.carried();
    const ended = [
      (await ana.readTask(from, second)).task,
      (await ana.readTask(from, third)).task,
    ].map((task) => [task?.ending, task?.detail]);

    assert.deepEqual(
      [ending[0], ending.at(-1)],
      [
        ["cursor", [first]],
        ["attend", [before.name]],
      ],
    );
    const tried = ending.slice(1, -1);
    assert.deepEqual(
      tried,
      tried.map(() => ["cursor", [second]]),
    );
    assert.ok(tried.length > 0);
    assert.deepEqual(found, ["attention", "taken", "taken"]);
    assert.deepEqual(carry, [second, third]);
    assert.deepEqual(textsOf(handed), [
      [second, "second"],
      [third, "third"],
    ]);
    assert.deepEqual(calls(proxy.bodies.slice(mark, between)), [["pull", [second, third]]]);
    assert.deepEqual(unended, []);
    assert.deepEqual(again, []);
    assert.deepEqual(calls(proxy.bodies.slice(between, last)), [
      ["cursor", [second]],
      ["cursor", [third]],
      ["attend", [after.name]],
    ]);
    assert.deepEqual(left, []);
    assert.deepEqual(ended, [
      ["completed", "attention"],
      ["completed", "attention"],
    ]);
  } finally {
    await proxy.close();
  }
});

/**
 * A carried task no longer held, ended or given back since, is refused and given up, and the turn
 * ends with nothing thrown and nothing carried.
 *
 * Scenario: ana sends bo three tasks, and he takes them; his first turn, through a proxy that loses
 * nothing, pulls the three, takes the second and the third on by a report of work on each, and
 * returns; ana then cancels the second, and bo gives the third back to his seat; a second turn
 * takes the first's carry, and returns.
 *
 * Expected behavior:
 * - the carry names the second and the third;
 * - the second turn's close throws nothing: it pulls both, refused, then each alone, refused, and
 *   its attend finds a turn the plane never opened;
 * - the second turn carries nothing; the third waits for a holder.
 */
test("a carried task that has ended or was given back is given up quietly", async () => {
  const { ana, from, at, tasks } = await sent(server(), 3, ["first", "second", "third"]);
  const [first = "", second = "", third = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  try {
    const before = bo.turn(at);
    await before.run(async () => {
      await before.pull([first, second, third]);
      await bo.act({ act: "report", as: { seat: at }, declared: [["task", second]] });
      await bo.act({ act: "report", as: { seat: at }, declared: [["task", third]] });
    });
    const carry = await before.carried();
    await ana.act({ act: "cancel", as: { seat: from }, declared: [["task", second]] });
    await bo.release(at, { task: third });
    const mark = proxy.bodies.length;
    const after = bo.turn(at, { carry });
    await after.run(async () => {
      await Promise.resolve();
    });
    const last = proxy.bodies.length;
    const left = await after.carried();

    assert.deepEqual(carry, [second, third]);
    assert.deepEqual(calls(proxy.bodies.slice(mark, last)), [
      ["pull", [second, third]],
      ["pull", [second]],
      ["pull", [third]],
      ["attend", [after.name]],
    ]);
    assert.equal(after.ended, true);
    assert.deepEqual(left, []);
    assert.equal((await ana.readTask(from, third)).task?.position, "waiting");
  } finally {
    await proxy.close();
  }
});

/**
 * An opened turn whose attend lands but whose answers are lost past the deadline counts as ended
 * once `Client.again` has settled that attend, and carries what stays held; a further end answers
 * from that record, and the next turn shows the carried task before its attend ends it.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his first turn pulls the two, and ends
 * through a proxy that loses every answer past the client's deadline, the first's cursor's among
 * them, so that the second's is never sent; with answers passing again, he sends the attend's retry
 * again through his client, reads the turn's carry, and ends the turn once more; a second turn at
 * his seat takes the carry, ends, then ends again.
 *
 * Expected behavior:
 * - the first end is left `Unsure`, and `again` answers the receipt of that attend's own id;
 * - the first task reads completed by attention, and the carry names the second alone;
 * - the further end answers nothing and sends nothing;
 * - the second turn's first end hands the second back, with ana's message; its second end ends
 *   it, completed by attention, and that turn carries nothing.
 */
test("a turn whose attend was settled through again carries, and the next turn ends it seen", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  try {
    const before = bo.turn(at);
    await before.pull([first, second]);
    const left = await unsureEnd(proxy, before);
    const receipt = await bo.again(left.retry);
    const carry = await before.carried();
    const mark = proxy.bodies.length;
    const settled = await before.end();
    const between = proxy.bodies.length;
    const after = bo.turn(at, { carry });
    const handed = await after.end();
    const again = await after.end();
    const none = await after.carried();
    const ended = (await ana.readTask(from, first)).task;
    const heldOn = (await ana.readTask(from, second)).task;

    assert.equal(receipt.id, left.retry.id);
    assert.deepEqual([ended?.ending, ended?.detail], ["completed", "attention"]);
    assert.deepEqual(carry, [second]);
    assert.deepEqual(settled, []);
    assert.equal(between, mark);
    assert.deepEqual(textsOf(handed), [[second, "second"]]);
    assert.deepEqual(again, []);
    assert.deepEqual(none, []);
    assert.deepEqual([heldOn?.ending, heldOn?.detail], ["completed", "attention"]);
  } finally {
    await proxy.close();
  }
});

/**
 * An attend left unsure that the turn's client settles counts the turn as ended even where an
 * earlier `again` of it threw: the client watches it until a receipt comes.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his turn pulls the two, and ends through a
 * proxy that loses every answer past the client's deadline, the first's cursor's among them, so
 * that the second's is never sent; with answers passing again, but his issuer giving a token the
 * server did not issue, he sends the attend's retry again through his client; with his issuer
 * giving the server's own token again, he sends it again; he reads the turn's carry, and ends the
 * turn once more.
 *
 * Expected behavior:
 * - the first `again` is left `Unsure`, as a retry may have landed before, and the second answers
 *   the receipt of the attend's own id;
 * - the turn has ended, and the carry names the second alone;
 * - the further end answers nothing and sends nothing.
 */
test("an attend settled by its client after an again that threw counts the turn ended", async () => {
  const { at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy] = await through(server(), at);
  let unissued = false;
  const issuer = (): string => (unissued ? "not-issued-by-this-server" : server().token);
  const bo = beside(server(), proxy, at, issuer);
  try {
    const before = bo.turn(at);
    await before.pull([first, second]);
    const { retry } = await unsureEnd(proxy, before);
    unissued = true;
    await assert.rejects(bo.again(retry), unsure);
    unissued = false;
    const receipt = await bo.again(retry);
    const ended = before.ended;
    const carry = await before.carried();
    const mark = proxy.bodies.length;
    const settled = await before.end();

    assert.deepEqual([receipt.id, receipt.digest], [retry.id, retry.digest]);
    assert.equal(ended, true);
    assert.deepEqual(carry, [second]);
    assert.deepEqual(settled, []);
    assert.equal(proxy.bodies.length, mark);
  } finally {
    await proxy.close();
  }
});

/**
 * An attend left unsure that another client sends again is not in the turn's client's record: the
 * turn counts as ended at its next end, which sends the attend once more, and then carries.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his turn pulls the two, and ends through a
 * proxy that loses every answer past the client's deadline, the first's cursor's among them, so
 * that the second's is never sent; with answers passing again, another client of his, through the
 * same proxy, sends the attend's retry again; he reads the turn's carry, ends the turn once more,
 * and reads its carry again.
 *
 * Expected behavior:
 * - the other client's `again` answers the receipt of the attend's own id;
 * - before the further end, the turn has not ended and carries nothing;
 * - the further end answers nothing and sends the retry's bytes once, and no new attend;
 * - the turn has ended, the carry names the second alone, and the first reads completed by
 *   attention.
 */
test("an attend another client settled ends the turn at its next end, sent once more", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const other = beside(server(), proxy, at);
  try {
    const before = bo.turn(at);
    await before.pull([first, second]);
    const { retry } = await unsureEnd(proxy, before);
    const receipt = await other.again(retry);
    const ended = before.ended;
    const unended = await before.carried();
    const mark = proxy.bodies.length;
    const settled = await before.end();
    const between = proxy.bodies.length;
    const carry = await before.carried();
    const found = (await ana.readTask(from, first)).task;

    assert.deepEqual([receipt.id, receipt.digest], [retry.id, retry.digest]);
    assert.equal(ended, false);
    assert.deepEqual(unended, []);
    assert.deepEqual(settled, []);
    assert.deepEqual(proxy.bodies.slice(mark, between), [retry.body]);
    assert.equal(before.ended, true);
    assert.deepEqual(carry, [second]);
    assert.deepEqual([found?.ending, found?.detail], ["completed", "attention"]);
  } finally {
    await proxy.close();
  }
});

/**
 * The client's record of an attend left unsure lasts until its turn has ended, and holds only what
 * a turn watches: an act left unsure outside a turn leaves nothing in it.
 *
 * Scenario: ana sends bo three tasks, and he takes them; one turn of his pulls the first, and
 * another the second, each ending through a proxy that loses every answer past the client's
 * deadline; then he answers the third, its answers lost too. With answers passing again, he sends
 * the first turn's attend again through his client and reads that turn's carry; ends the second
 * turn once more; and sends the answer's retry again. Then he sends each attend's retry again
 * once more.
 *
 * Expected behavior:
 * - the answer is left `Unsure`, and its `again` answers the receipt of its own id;
 * - both turns have ended;
 * - the client holds no receipt of either attend, nor of the answer, even after each attend is
 *   sent again once more.
 */
test("a client keeps nothing of a turn that has ended, nor of an act no turn watches", async () => {
  const { at, tasks } = await sent(server(), 3, ["first", "second", "third"]);
  const [first = "", second = "", third = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  try {
    const turns: Turn[] = [];
    const retries = [];
    for (const task of [first, second]) {
      const turn = bo.turn(at);
      // oxlint-disable-next-line no-await-in-loop -- one turn after the other
      await turn.pull([task]);
      // oxlint-disable-next-line no-await-in-loop -- one turn after the other
      retries.push((await unsureEnd(proxy, turn)).retry);
      turns.push(turn);
    }
    proxy.lose = EVERY;
    const lost = await bo.answer(at, third, "lost").catch((error: unknown) => error);
    proxy.lose = 0;
    assert.ok(unsure(lost));
    const [one, two] = retries;
    assert.ok(one !== undefined && two !== undefined);
    await bo.again(one);
    await turns[0]?.carried();
    await turns[1]?.end();
    const receipt = await bo.again(lost.retry);
    const kept = [one, two, lost.retry].map((retry) => bo.settled(retry.id));
    await bo.again(one);
    await bo.again(two);
    const keptAfter = [one, two].map((retry) => bo.settled(retry.id));

    assert.equal(receipt.id, lost.retry.id);
    assert.deepEqual(
      turns.map((turn) => turn.ended),
      [true, true],
    );
    assert.deepEqual(kept, [undefined, undefined, undefined]);
    assert.deepEqual(keptAfter, [undefined, undefined]);
  } finally {
    await proxy.close();
  }
});

/**
 * A turn whose attend was left unsure ends by that attend alone: a further end sends its retry
 * again, byte for byte, where nothing has settled it, and sends nothing where `Client.again` has.
 *
 * Scenario: ana sends bo two tasks, and he takes them; one turn of his pulls the first, and
 * another the second, each ending through a proxy that loses every answer past the client's
 * deadline; with answers passing again, the first turn's attend is sent again through his client,
 * and each turn is ended once more.
 *
 * Expected behavior:
 * - each first end is left `Unsure`;
 * - the first turn's further end sends nothing; the second's sends its attend's retry, the same
 *   bytes, and no new attend;
 * - both turns have ended, and both tasks read completed by attention.
 */
test("an attend left unsure is sent again by a further end, and never once settled", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [proxy, bo] = await through(server(), at);
  try {
    const turns: Turn[] = [];
    const retries = [];
    for (const task of tasks) {
      const turn = bo.turn(at);
      // oxlint-disable-next-line no-await-in-loop -- one turn after the other
      await turn.pull([task]);
      // oxlint-disable-next-line no-await-in-loop -- one turn after the other
      retries.push((await unsureEnd(proxy, turn)).retry);
      turns.push(turn);
    }
    const [one, two] = retries;
    assert.ok(one !== undefined && two !== undefined);
    await bo.again(one);
    const sentBy: string[][] = [];
    for (const turn of turns) {
      const mark = proxy.bodies.length;
      // oxlint-disable-next-line no-await-in-loop -- one turn after the other
      await turn.end();
      sentBy.push(proxy.bodies.slice(mark));
    }

    assert.deepEqual(sentBy, [[], [two.body]]);
    assert.deepEqual(
      turns.map((turn) => turn.ended),
      [true, true],
    );
    for (const task of tasks) {
      // oxlint-disable-next-line no-await-in-loop -- one read after the other
      const found = (await ana.readTask(from, task)).task;
      assert.deepEqual([found?.ending, found?.detail], ["completed", "attention"]);
    }
  } finally {
    await proxy.close();
  }
});

/**
 * `no_such_turn` ends quietly only a turn that no pull opened, which the plane cannot know: an
 * opened turn the plane no longer knows is refused, its end left undone.
 *
 * Scenario: ana sends bo two tasks, and he takes them; two turns of his share one name, the first
 * pulling the first task and the second the second; the first ends; then the second ends. A third
 * turn, which pulls nothing, ends.
 *
 * Expected behavior:
 * - the second turn's end is refused `no_such_turn`, the turn not ended;
 * - the third's end answers nothing and throws nothing, the turn ended.
 */
test("an opened turn the plane does not know is refused, and one never opened ends quietly", async () => {
  const { at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  try {
    const name = `t-${crypto.randomUUID().replaceAll("-", "")}`;
    const one = bo.turn(at, { name });
    const other = bo.turn(at, { name });
    await one.pull([first]);
    await other.pull([second]);
    await one.end();
    await assert.rejects(other.end(), (error) => refused(error, "no_such_turn"));
    const never = bo.turn(at);
    const quiet = await never.end();

    assert.equal(other.ended, false);
    assert.deepEqual(quiet, []);
    assert.equal(never.ended, true);
  } finally {
    await proxy.close();
  }
});

/**
 * A task a failed pull owed is carried when the turn ends before the duty could pull it again, as
 * a task shown is.
 *
 * Scenario: bo's turn pulls the first task through a proxy that loses every answer; the clock
 * then moves past the hour from that pull; the proxy passes answers, and the turn ends, its duty
 * refused `turn_ended`; bo reads the turn's carry.
 *
 * Expected behavior:
 * - the end is refused `turn_ended`, and the turn says it has ended;
 * - the carry names the first task.
 */
test("a task still owed when its turn ends is carried", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const [proxy, bo] = await through(server(), at, EVERY);
  const turn = bo.turn(at);
  let carry: string[] = [];
  try {
    await assert.rejects(turn.pull([task]));
    await server().moved((await server().moved(0)) + 3601);
    proxy.lose = 0;
    await assert.rejects(turn.end(), (error) => refused(error, "turn_ended"));
    carry = await turn.carried();
  } finally {
    await proxy.close();
  }

  assert.equal(turn.ended, true);
  assert.deepEqual(carry, [task]);
});

/**
 * A carried task whose read is refused stays in the carry: the refusal says nothing of where the
 * task is.
 *
 * Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy, pulls the
 * second, then the first, and returns, answering nothing; the proxy then answers the next call in
 * its place with the wire's refusal `not_held`, and bo reads the turn's carry.
 *
 * Expected behavior:
 * - the carry reads the second, refused, then the first, which has ended;
 * - the carry names the second.
 */
test("a carried task whose read is refused stays in the carry", async () => {
  const { at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const [proxy, bo] = await through(server(), at);
  const turn = bo.turn(at);
  let carry: string[] = [];
  let mark = 0;
  try {
    await turn.run(async () => {
      await turn.pull([second]);
      await turn.pull([first]);
    });
    proxy.instead = answered(
      "409 Conflict",
      "application/problem+json",
      JSON.stringify({
        type: "https://w3id.org/munus/reasons/not_held",
        status: 409,
        title: "A refusal.",
        code: "refused",
        reason: "not_held",
        details: {},
        fix: "Read the server's reasons.",
      }),
    );
    proxy.lose = 1;
    mark = proxy.bodies.length;
    carry = await turn.carried();
  } finally {
    await proxy.close();
  }

  assert.deepEqual(calls(proxy.bodies.slice(mark)), [
    ["read", [second]],
    ["read", [first]],
  ]);
  assert.deepEqual(carry, [second]);
});
