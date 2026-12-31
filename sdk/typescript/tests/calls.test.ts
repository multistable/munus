// SPDX-License-Identifier: Apache-2.0
/**
 * The calls a tool makes against a live server in development: the acts `send`, `take`,
 * `answer`, `refuse`, `release` and `attend`; the signal `pull`; and the reads of a task and of a
 * message, each answered in the wire's shape.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import type { Client } from "../src/client.ts";
import type { Receipt } from "../src/wire/receipt.ts";
import { digestOf } from "../src/digest.ts";
import { refused } from "../src/errors.ts";
import { registered, served, unattended } from "./served.ts";

const server = served();

/** Ana's task to bo, each registered: ana, her seat, bo, his seat, and the task. */
async function sent(): Promise<[Client, string, Client, string, string]> {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  const receipt = await ana.send(from, to, `status? ${crypto.randomUUID()}`);
  return [ana, from, bo, to, receipt.opened[0]?.fact ?? ""];
}

/**
 * A send opens a task at the seat it is to, which its sender reads as waiting.
 *
 * Scenario: ana and bo each register at their own seat; ana sends bo a task by `act`; she reads it.
 *
 * Expected behavior:
 * - the receipt names the act's id and the digest of the act with that id, and opens one task,
 *   admitted;
 * - the task reads as waiting.
 */
test("a send opens a task its sender reads waiting", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const act = { act: "send", as: { seat: from }, declared: [to], content: "status?" };

  const receipt = await ana.act(act);
  const [task] = receipt.opened;

  assert.equal(receipt.digest, await digestOf({ id: receipt.id, ...act }));
  assert.deepEqual([task?.kind, receipt.outcome], ["task", "admitted"]);
  const seen = await ana.readTask(from, task?.fact ?? "");
  assert.equal(seen.task?.position, "waiting");
});

/**
 * What is sent is what the digest read: a value `JSON.stringify` writes otherwise than it holds
 * it, a key of `undefined` and a negative zero, is hashed as it is sent, so the server's receipt
 * names the digest the client made.
 *
 * Scenario: ana sends bo a content holding a key whose value is `undefined`, `-0`, and a text with
 * U+2028.
 *
 * Expected behavior:
 * - the send answers its receipt: the server's digest of what it was sent is the client's.
 */
test("what is sent hashes to the digest the client names", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const content = { left: undefined, zero: -0, text: "a\u2028b" };

  const receipt = await ana.send(from, to, content);

  const act = { id: receipt.id, act: "send", as: { seat: from }, declared: [to], content };
  assert.equal(receipt.digest, await digestOf(act));
});

/**
 * A task its seat takes and answers ends completed by the answer.
 *
 * Scenario: ana sends bo a task; bo takes it, then answers it; ana reads it.
 *
 * Expected behavior:
 * - the task reads closed, completed, its detail `answer`.
 */
test("a take then an answer completes the task", async () => {
  const [ana, from, bo, to, task] = await sent();

  await bo.take(to, task);
  await bo.answer(to, task, "all well");
  const seen = (await ana.readTask(from, task)).task;

  assert.deepEqual([seen?.position, seen?.ending, seen?.detail], ["closed", "completed", "answer"]);
});

/**
 * An answer of a task that had already ended is recorded, and its receipt says how it ended.
 *
 * Scenario: ana sends bo two tasks; bo takes both; ana cancels the first; bo answers each.
 *
 * Expected behavior:
 * - the first answer's receipt says `late`, `canceled`, and the task reads canceled;
 * - the second's, in its time, has no `late`.
 */
test("the receipt of an answer that came too late says how the task had ended", async () => {
  const [ana, from, bo, to, task] = await sent();
  const other = (await ana.send(from, to, `and the other? ${crypto.randomUUID()}`)).opened[0];
  await bo.take(to, task);
  await bo.take(to, other?.fact ?? "");
  await ana.act({ act: "cancel", as: { seat: from }, declared: [["task", task]] });

  const late = await bo.answer(to, task, "all well");
  const inTime = await bo.answer(to, other?.fact ?? "", "all well");

  assert.equal(late.late, "canceled");
  assert.equal((await ana.readTask(from, task)).task?.ending, "canceled");
  assert.ok(!("late" in inTime));
});

/**
 * A task's holder asks its sender a question on the task, reads the reply and answers: one task
 * from start to end, however often the question is sent.
 *
 * Scenario: ana sends bo a task and bo takes it. bo asks ana about it, to be replied to within the
 * hour, twice under one id; ana replies on the task; bo pulls it, reads what the pull names last,
 * and answers the task.
 *
 * Expected behavior:
 * - the question is one message, named by both receipts; the task reads `input_required` and says
 *   by when the reply is due;
 * - after the reply the task reads `working`, with no reply due;
 * - the pull names the question and the reply, and the reply reads as ana said it;
 * - the answer completes the task.
 */
test("a question waits for its reply, and each is one message under a retry", async () => {
  const [ana, from, bo, to, task] = await sent();
  await bo.take(to, task);
  const due = Number((await ana.readTask(from, task)).task?.opened_at) + 3600;

  const first = await bo.send(to, from, "in which base?", { about: task, replyBy: due, id: "q1" });
  const second = await bo.send(to, from, "in which base?", { about: task, replyBy: due, id: "q1" });
  const asked = (await ana.readTask(from, task)).task;
  const reply = await ana.send(from, to, "ten", { about: task, joins: true });
  const replied = (await ana.readTask(from, task)).task;
  const shown = (await bo.pull(to, "work", [task])).shown[0];
  const said = (await bo.readMessage(to, shown?.joined_messages?.at(-1) ?? "")).message;
  await bo.answer(to, task, "11");

  assert.deepEqual(first, second);
  const named = [first, reply].map((receipt) => receipt.opened[0]);
  assert.deepEqual(
    named.map((fact) => fact?.kind),
    ["message", "message"],
  );
  assert.deepEqual([asked?.position, asked?.reply_by], ["input_required", String(due)]);
  assert.deepEqual([replied?.position, replied?.reply_by], ["working", undefined]);
  assert.deepEqual(
    shown?.joined_messages,
    named.map((fact) => fact?.fact),
  );
  assert.deepEqual([said?.text, said?.author, said?.about], ["ten", from, task]);
  assert.equal((await ana.readTask(from, task)).task?.detail, "answer");
});

/**
 * A send that may only join a task opens none, and one in a conversation's thread opens a new one
 * there.
 *
 * Scenario: ana sends bo a task, naming the conversation, and cancels it; then says about it, held
 * to joining it; and then sends in the thread of the first message.
 *
 * Expected behavior:
 * - the first message reads the conversation's name;
 * - the send about the ended task is refused `closed`;
 * - the one in the thread opens a new task, whose message is in the first message's thread.
 */
test("a send that may only join is refused once its task has ended", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  const receipt = await ana.send(from, to, "two seats", { context: "trip to Lisbon" });
  const task = receipt.opened[0]?.fact ?? "";
  const first = (await ana.readTask(from, task)).task?.message ?? "";
  await ana.act({ id: "c1", act: "cancel", as: { seat: from }, declared: [["task", task]] });

  await assert.rejects(
    ana.send(from, to, "by the window", { about: task, joins: true }),
    (error: unknown) => refused(error, "closed"),
  );
  const again = (await ana.send(from, to, "three seats", { thread: first })).opened[0];

  assert.equal((await bo.readMessage(to, first)).message?.context, "trip to Lisbon");
  assert.equal(again?.kind, "task");
  const message = (await ana.readTask(from, again?.fact ?? "")).task?.message ?? "";
  assert.equal((await ana.readMessage(from, message)).message?.thread, first);
});

/**
 * What no one send says is a `RangeError` before anything is sent, and never the plane's refusal.
 *
 * Scenario: ana sends bo a message with each pair of options that are at odds, or one that rests
 * on `about` with none.
 *
 * Expected behavior:
 * - each throws `RangeError`, and bo's seat is served nothing.
 */
test("a send that says two things at odds is refused before it is sent", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const atOdds = [
    { about: "task-1", thread: "message-1" },
    { about: "task-1", context: "trip" },
    { thread: "message-1", context: "trip" },
    { joins: true },
    { replyBy: 7200 },
    { thread: "message-1", replyBy: 7200 },
    { about: "task-1", joins: true, deadline: 7200 },
    { about: "task-1", joins: true, parent: "task-2" },
  ];

  const refusals = await Promise.all(
    atOdds.map((stated) => ana.send(from, to, "status?", stated).catch((error: unknown) => error)),
  );

  assert.ok(refusals.every((error) => error instanceof RangeError));
  assert.equal(await unattended(server(), to), "0");
});

/**
 * What an answer says is read by the asker and by the one who answered, and by nobody else.
 *
 * Scenario: ana sends bo a task; bo takes it, then answers it with an object; ana reads the task,
 * then the message it names as its answer, as bo does; and cy, at a seat of his own, reads that
 * message and one that does not exist.
 *
 * Expected behavior:
 * - the task names its answer, the one message that joined it;
 * - ana and bo read the message: bo's, of the kind `answer`, about the task, its text the object;
 * - cy reads `nothing` of both, the same.
 */
test("an answer is read by its two seats and by no other", async () => {
  const [ana, from, bo, to, task] = await sent();
  const [cy, elsewhere] = await registered(server(), "cy");
  await bo.take(to, task);
  await bo.answer(to, task, { state: "ready" });

  const seen = (await ana.readTask(from, task)).task;
  const answer = seen?.answer ?? "";
  const said = [await ana.readMessage(from, answer), await bo.readMessage(to, answer)];
  const unseen = [
    await cy.readMessage(elsewhere, answer),
    await cy.readMessage(elsewhere, "message-0"),
  ];

  assert.deepEqual(seen?.joined_messages, [answer]);
  assert.deepEqual(said[0], said[1]);
  const message = said[0]?.message;
  assert.deepEqual([message?.author, message?.kind, message?.about], [to, "answer", task]);
  assert.deepEqual(message?.text, { state: "ready" });
  assert.deepEqual(unseen, [{ nothing: {} }, { nothing: {} }]);
});

/**
 * A task its seat refuses, giving the reason `declined`, ends refused, declined.
 *
 * Scenario: ana sends bo a task; bo refuses it, giving `declined`; ana reads it.
 *
 * Expected behavior:
 * - the task reads closed, refused, its detail `declined`.
 */
test("a refusal with its reason ends the task refused", async () => {
  const [ana, from, bo, to, task] = await sent();

  await bo.refuse(to, task, { reason: "declined" });
  const seen = (await ana.readTask(from, task)).task;

  assert.deepEqual([seen?.position, seen?.ending, seen?.detail], ["closed", "refused", "declined"]);
});

/**
 * A task its taker releases waits again at its seat; a release naming both a task and a hold, or
 * neither, is refused before it is sent.
 *
 * Scenario: ana sends bo a task; bo takes it, then releases it; ana reads it; bo releases naming
 * both, then neither, as a caller without the types may.
 *
 * Expected behavior:
 * - the task reads as taken after the take, and as waiting after the release;
 * - the two last each throw `RangeError`.
 */
test("a task given back waits again", async () => {
  const [ana, from, bo, to, task] = await sent();

  await bo.take(to, task);
  const taken = (await ana.readTask(from, task)).task?.position;
  await bo.release(to, { task });
  const waiting = (await ana.readTask(from, task)).task?.position;
  const untyped: unknown[] = [{ task, hold: "hold-1" }, {}];
  const refusals = await Promise.all(
    untyped.map((what) =>
      // @ts-expect-error a release's `what` as a caller without the types may give it (TS2345)
      bo.release(to, what).catch((error: unknown) => error),
    ),
  );

  assert.deepEqual([taken, waiting], ["taken", "waiting"]);
  assert.ok(refusals.every((error) => error instanceof RangeError));
});

/**
 * A pull fetches a task its puller holds into a turn, showing it, and an attend ends the turn.
 *
 * Scenario: ana sends bo a task; bo takes it, pulls it into the turn `u1`, attends `u1`, then
 * pulls it into `u1` again.
 *
 * Expected behavior:
 * - the pull keeps `u1`, showing the task with ana's message;
 * - the attend answers its receipt;
 * - the pull after it is refused `turn_ended`.
 */
test("a pull shows a task and an attend ends its turn", async () => {
  const [, from, bo, to, task] = await sent();

  await bo.take(to, task);
  const kept = await bo.pull(to, "u1", [task]);
  const attended = await bo.attend(to, "u1");

  await assert.rejects(bo.pull(to, "u1", [task]), (error: unknown) => refused(error, "turn_ended"));
  assert.deepEqual([kept.turn, kept.shown.map((shown) => shown.task)], ["u1", [task]]);
  assert.equal(kept.shown[0]?.message.author, from);
  assert.deepEqual(attended.opened, []);
});

/**
 * A seat's cursor is kept on a task it holds, and what comes back names the task and the position
 * shown at the seat; on a task it does not hold, nothing is kept; and a cursor made as another seat
 * than its task's is refused.
 *
 * Scenario: ana sends bo two tasks; bo reports a cursor of the first before he takes it; takes
 * it, and reports one again; reports one of the second, which he has not taken; then one of the
 * first made as ana's seat.
 *
 * Expected behavior:
 * - before the take and for the task not taken, munus keeps nothing: no `kept` and no `task`;
 * - after the take, it names the task, and the position `0`, since no news was reported there;
 * - the cursor made as ana's seat is refused `not_built`: a cursor is kept at its task's seat.
 */
test("a cursor is kept on a task its seat holds, and refused as another seat", async () => {
  const [ana, from, bo, to, task] = await sent();
  const other = (await ana.send(from, to, `and the other? ${crypto.randomUUID()}`)).opened[0];

  const untaken = await bo.cursor(to, task);
  await bo.take(to, task);
  const taken = await bo.cursor(to, task);
  const notHeld = await bo.cursor(to, other?.fact ?? "");
  const elsewhere = await bo.cursor(from, task).catch((error: unknown) => error);

  assert.deepEqual([untaken, notHeld], [{}, {}]);
  assert.deepEqual(taken, { kept: "0", task });
  assert.ok(refused(elsewhere, "not_built"), String(elsewhere));
});

/**
 * A signal written by hand is sent as it is written and answered whole, in the wire's shape of
 * what was kept, as the calls that wrap it are.
 *
 * Scenario: ana sends bo a task and bo takes it; bo reports a cursor of it through `cursor`, then
 * the same signal written by hand through `signal`.
 *
 * Expected behavior:
 * - `signal` answers the whole of what munus kept, `{ cursor: … }`, whose position is the one
 *   `cursor` answered.
 */
test("a signal written by hand is answered whole", async () => {
  const [, , bo, to, task] = await sent();
  await bo.take(to, task);
  const wrapped = await bo.cursor(to, task);

  const answered = await bo.signal({ cursor: { as: { seat: to }, task } });

  assert.deepEqual(answered, { cursor: wrapped });
});

/**
 * An act is sent as its content was when it was called, and hashed so: a change made to the
 * content on the next line is neither sent nor hashed.
 *
 * Scenario: ana sends bo a content that is an object, and on the next line changes its text.
 *
 * Expected behavior:
 * - the send answers its receipt, whose digest is that of the act with the first text;
 * - bo's message reads the first text, and one task waits at his seat.
 */
test("an act is sent as its content was called, whatever changes after", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  const said = { text: "first" };

  const sending = ana.send(from, to, said);
  said.text = "second";
  const receipt = await sending;

  const act = {
    id: receipt.id,
    act: "send",
    as: { seat: from },
    declared: [to],
    content: { text: "first" },
  };
  assert.equal(receipt.digest, await digestOf(act));
  const message = (await bo.readTask(to, receipt.opened[0]?.fact ?? "")).task?.message ?? "";
  assert.deepEqual((await bo.readMessage(to, message)).message?.text, { text: "first" });
  assert.equal(await unattended(server(), to), "1");
});

/**
 * A loop that reuses one object sends each of its states under its own id.
 *
 * Scenario: ana sends bo one object three times without waiting, changing its number before each
 * send; then waits for the three.
 *
 * Expected behavior:
 * - three receipts of three ids, each opening a task;
 * - the three messages read 1, 2 and 3, in the order sent.
 */
test("a loop that reuses one object sends each of its states", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  const shared = { n: 0 };
  const sends: Promise<Receipt>[] = [];

  for (const n of [1, 2, 3]) {
    shared.n = n;
    sends.push(ana.send(from, to, shared));
  }
  const receipts = await Promise.all(sends);

  assert.equal(new Set(receipts.map((receipt) => receipt.id)).size, 3);
  const texts = await Promise.all(
    receipts.map(async (receipt) => {
      const task = (await bo.readTask(to, receipt.opened[0]?.fact ?? "")).task;
      return (await bo.readMessage(to, task?.message ?? "")).message?.text;
    }),
  );
  assert.deepEqual(texts, [{ n: 1 }, { n: 2 }, { n: 3 }]);
});

/**
 * An act's `id`, where one is given, is a text: any other is refused before anything is sent, and
 * never replaced by one the client makes.
 *
 * Scenario: ana sends bo an act whose `id` is the number 5, as a caller without the types may.
 *
 * Expected behavior:
 * - it throws `RangeError`, naming `id`;
 * - no task waits at bo's seat.
 */
test("an act's id that is not a text is refused before it is sent", async () => {
  const [ana, from] = await registered(server(), "ana");
  const [, to] = await registered(server(), "bo");
  const id: unknown = 5;

  const refusal = await ana
    // @ts-expect-error an id that is a number, as a caller without the types may give it (TS2322)
    .act({ id, act: "send", as: { seat: from }, declared: [to], content: "status?" })
    .catch((error: unknown) => error);

  assert.ok(refusal instanceof RangeError, String(refusal));
  assert.match(refusal.message, /`id`/u);
  assert.equal(await unattended(server(), to), "0");
});
