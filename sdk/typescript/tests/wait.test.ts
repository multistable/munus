// SPDX-License-Identifier: Apache-2.0
/**
 * The sender's wait, against a server on the system's clock: held until the task ends, past the
 * client's own timeout, and answered `ended`, with what the answer says; answered at once,
 * `not_ended`, for no seconds; `asked` once its task asks, where it waits for that too; and
 * `nothing` for what its waiter cannot see. A runtime's wait on its own seat, answered `waiting`
 * once a task waits there, and refused `not_holder` to another; a holder's wait for a change. A
 * wait whose connection drops asks again for the whole seconds left of it, never its first
 * seconds again.
 *
 * Where a test needs something to happen while a wait is held, it happens once the proxy has
 * heard the wait, never after a time of the wall clock; one test waits past the client's timeout,
 * which is what it holds.
 */

import assert from "node:assert/strict";
import { test } from "node:test";
import { setTimeout } from "node:timers/promises";

import { Client } from "../src/client.ts";
import type { ClientOptions } from "../src/client.ts";
import { notTheShape, refused, unauthenticated, unreachable } from "../src/errors.ts";
import { Proxy, answered } from "./proxy.ts";
import { registered, served } from "./served.ts";

const server = served();

/** The principal whose seat is `seat`, `agent/<principal>`. */
function principalOf(seat: string): string {
  return seat.slice("agent/".length);
}

/** A client of the principal of `seat` at `url`, a proxy's, with the server's token and `options`. */
function through(url: string, seat: string, options: Partial<ClientOptions> = {}): Client {
  return new Client({
    server: url,
    token: () => server().token,
    principal: principalOf(seat),
    ...options,
  });
}

/** Ana and bo, each registered at a seat of their own: ana's client, her seat, bo's, his seat. */
async function seats(): Promise<[Client, string, Client, string]> {
  const [ana, from] = await registered(server(), "ana");
  const [bo, to] = await registered(server(), "bo");
  return [ana, from, bo, to];
}

/** The task that `from`'s send to `to` opened, sent by `client`. */
async function opened(client: Client, from: string, to: string, text = "status?"): Promise<string> {
  const receipt = await client.send(from, to, text);
  const fact = receipt.opened?.[0]?.fact;
  assert.ok(fact !== undefined, JSON.stringify(receipt));
  return fact;
}

/** The `of` each body `proxy` heard names. */
function named(bodies: readonly string[]): unknown[] {
  return bodies.map((body) => {
    const read: unknown = JSON.parse(body);
    const of: unknown =
      typeof read === "object" && read !== null ? Reflect.get(read, "of") : undefined;
    return of;
  });
}

/**
 * A wait is held by the server until its task ends, however long past the client's timeout.
 *
 * Scenario: ana sends bo a task, and bo takes it; ana waits on it for up to ten seconds, through a
 * proxy that loses nothing, her client's timeout 200 ms; once the proxy has heard the wait, and
 * 400 ms on, past that timeout, bo answers it.
 *
 * Expected behavior:
 * - the wait answers `ended`, seeing the task closed, completed by its answer, and beside it that
 *   message: bo's, `done`;
 * - it answered no sooner than bo's answer, and within its ten seconds;
 * - it took one attempt, and the read of the answer one more: the proxy passed two calls, the
 *   second of the message the task names.
 */
test("a wait held past the client's timeout answers ended once its task ends", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  const proxy = await Proxy.start(server().api, 0);
  try {
    const began = performance.now();
    const waiting = through(proxy.url, from, { timeout: 200 }).waitTask(from, task, {
      seconds: 10,
    });
    await proxy.heard(1);
    await setTimeout(400);
    await bo.answer(to, task, "done");

    const waited = await waiting;

    const took = performance.now() - began;
    const seen = waited.seen[0]?.task;
    assert.deepEqual([waited.waited, seen?.ending, seen?.detail], ["ended", "completed", "answer"]);
    assert.deepEqual([waited.answer?.author, waited.answer?.text], [to, "done"]);
    assert.ok(took >= 400 && took < 10_000, String(took));
    assert.deepEqual(named(proxy.bodies), [{ task }, { message: seen?.answer }]);
  } finally {
    await proxy.close();
  }
});

/** The wire's refusal `not_built`, of 501, each of its fields given: one no later call undoes. */
const NOT_BUILT = JSON.stringify({
  type: "https://w3id.org/munus/reasons/not_built",
  status: 501,
  title: "Not built.",
  code: "generic",
  reason: "not_built",
  details: {},
  fix: "Use what the server builds.",
});

/** The reads of an answer that fail for good: what the proxy answers each, and the kind it is. */
const FAILED_FOR_GOOD: readonly (readonly [string, string, (error: unknown) => boolean])[] = [
  ["refused", answered("501 Not Implemented", "application/problem+json", NOT_BUILT), refused],
  ["not let in", answered("401 Unauthorized", "text/plain", ""), unauthenticated],
  ["of no shape", answered("404 Not Found", "text/plain", "no such page"), notTheShape],
];

/**
 * A wait whose answer cannot be read for good gives the ending alone, and the read says why.
 *
 * Scenario: bo answers the task ana sent him; for each of three answers, she waits on it through a
 * proxy that passes the wait on and answers each call after it in the server's place: the wire's
 * refusal `not_built`, which stays; a 401; and a page that is no answer. Then she reads the
 * message the task names as its answer.
 *
 * Expected behavior:
 * - each wait answers `ended`, the task completed by an answer it names, with no `answer` beside;
 * - each read fails with what the proxy answered: refused, unauthenticated, not the shape.
 */
test("a wait whose answer cannot be read for good gives the ending", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  await bo.answer(to, task, "done");

  for (const [, instead, kind] of FAILED_FOR_GOOD) {
    // oxlint-disable-next-line no-await-in-loop -- each answer is tried through its own proxy, in turn
    const proxy = await Proxy.start(server().api, 4);
    proxy.passing = 1;
    proxy.instead = instead;
    try {
      const waiter = through(proxy.url, from);
      // oxlint-disable-next-line no-await-in-loop -- as above
      const waited = await waiter.waitTask(from, task, { seconds: 0 });
      const seen = waited.seen[0]?.task;
      // oxlint-disable-next-line no-await-in-loop -- as above
      const read = await waiter
        .readMessage(from, seen?.answer ?? "")
        .catch((error: unknown) => error);

      assert.deepEqual(
        [waited.waited, seen?.ending, seen?.detail],
        ["ended", "completed", "answer"],
      );
      assert.ok(!Object.hasOwn(waited, "answer"));
      assert.ok(kind(read), String(read));
    } finally {
      // oxlint-disable-next-line no-await-in-loop -- as above
      await proxy.close();
    }
  }
});

/**
 * A read of the answer that comes to no answer fails the wait, which is safe to make again: the
 * same wait answers it whole.
 *
 * Scenario: bo answers the task ana sent him; she waits on it through a proxy that passes the wait
 * on and loses the one attempt her client's deadline of nothing leaves for the read; then again.
 *
 * Expected behavior:
 * - the first wait fails `Unreachable`;
 * - the second gives the ending, and beside it the answer, `done`.
 */
test("a wait whose read of the answer is lost fails and is safe to make again", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  await bo.answer(to, task, "done");
  const proxy = await Proxy.start(server().api, 1);
  proxy.passing = 1;
  try {
    const waiter = through(proxy.url, from, { deadline: 0 });

    const first = await waiter
      .waitTask(from, task, { seconds: 0 })
      .catch((error: unknown) => error);
    const waited = await waiter.waitTask(from, task, { seconds: 0 });

    assert.ok(unreachable(first), String(first));
    assert.deepEqual([waited.waited, waited.answer?.text], ["ended", "done"]);
  } finally {
    await proxy.close();
  }
});

/**
 * A wait on a task that ended otherwise gives the ending alone, and makes no second read.
 *
 * Scenario: ana sends bo a task, which he refuses; and another, which she cancels; she waits on
 * each for 0 seconds, through a proxy that loses nothing.
 *
 * Expected behavior:
 * - the first wait answers `ended`, the task refused, its reason `declined`; the second, canceled;
 * - neither gives an `answer`, and the proxy passed the two waits alone.
 */
test("a wait on a task no answer ended gives none", async () => {
  const [ana, from, bo, to] = await seats();
  const declined = await opened(ana, from, to, "0?");
  const canceled = await opened(ana, from, to, "1?");
  await bo.refuse(to, declined, { reason: "declined" });
  await ana.act({ act: "cancel", as: { seat: from }, declared: [["task", canceled]] });
  const proxy = await Proxy.start(server().api, 0);
  try {
    const waiter = through(proxy.url, from);

    const waits = [
      await waiter.waitTask(from, declined, { seconds: 0 }),
      await waiter.waitTask(from, canceled, { seconds: 0 }),
    ];

    const endings = waits.map((wait) => [wait.waited, wait.seen[0]?.task?.ending]);
    assert.deepEqual(endings, [
      ["ended", "refused"],
      ["ended", "canceled"],
    ]);
    assert.equal(waits[0]?.seen[0]?.task?.detail, "declined");
    assert.deepEqual(
      waits.map((wait) => Object.hasOwn(wait, "answer")),
      [false, false],
    );
    assert.equal(proxy.bodies.length, 2);
  } finally {
    await proxy.close();
  }
});

/**
 * A wait of 0 seconds on a task that is open answers at once.
 *
 * Scenario: ana sends bo a task, and waits on it for 0 seconds.
 *
 * Expected behavior:
 * - the wait answers `not_ended`, seeing the task waiting.
 */
test("a wait of no seconds answers at once not ended", async () => {
  const [ana, from, , to] = await seats();
  const task = await opened(ana, from, to);

  const waited = await ana.waitTask(from, task, { seconds: 0 });

  assert.deepEqual([waited.waited, waited.seen[0]?.task?.position], ["not_ended", "waiting"]);
});

/**
 * A wait on a task its waiter sees nothing of answers `nothing`, seeing nothing.
 *
 * Scenario: ana waits for 0 seconds on a task that does not exist.
 *
 * Expected behavior:
 * - the wait answers `nothing`, with nothing seen.
 */
test("a wait on what its waiter cannot see answers nothing", async () => {
  const [ana, from] = await registered(server(), "ana");

  const waited = await ana.waitTask(from, "task-0", { seconds: 0 });

  assert.deepEqual([waited.waited, waited.seen], ["nothing", []]);
});

/**
 * A wait until asked is held until its task asks its sender a question, or ends.
 *
 * Scenario: ana sends bo two tasks, and bo takes both and answers the second; ana waits on the
 * first until asked for up to ten seconds, through a proxy; once the proxy has heard the wait, bo
 * asks her a question about it, with a time to reply by. Then she waits until the end on the
 * first, and until asked on the second, each for no seconds.
 *
 * Expected behavior:
 * - the first wait answers `asked`, seeing the task `input_required`, with no `answer`;
 * - the wait until the end on the same task answers `not_ended`;
 * - the wait until asked on the answered task answers `ended`, with what the answer says.
 */
test("a wait until asked answers asked once its task asks, and ended once it ends", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to, "0?");
  const done = await opened(ana, from, to, "1?");
  await bo.take(to, task);
  await bo.take(to, done);
  await bo.answer(to, done, "done");
  const due = Number((await ana.readTask(from, task)).task?.opened_at ?? 0) + 3600;
  const proxy = await Proxy.start(server().api, 0);
  try {
    const waiting = through(proxy.url, from).waitTask(from, task, {
      seconds: 10,
      until: "asked",
    });
    await proxy.heard(1);
    await bo.send(to, from, "which?", { about: task, replyBy: due });

    const waited = await waiting;
    const atTheEnd = await ana.waitTask(from, task, { seconds: 0 });
    const ended = await ana.waitTask(from, done, { seconds: 0, until: "asked" });

    assert.deepEqual([waited.waited, waited.seen[0]?.task?.position], ["asked", "input_required"]);
    assert.ok(!Object.hasOwn(waited, "answer"));
    assert.equal(atTheEnd.waited, "not_ended");
    assert.deepEqual([ended.waited, ended.answer?.text], ["ended", "done"]);
  } finally {
    await proxy.close();
  }
});

/**
 * A runtime's wait on its own seat is held until a task waits there for a holder.
 *
 * Scenario: bo waits on his own seat for up to ten seconds, through a proxy; once the proxy has
 * heard the wait, ana sends him a task. Then ana waits on bo's seat as bo's.
 *
 * Expected behavior:
 * - bo's wait answers `waiting`, seeing his seat with that task waiting;
 * - ana's wait is refused `not_holder`.
 */
test("a wait on a seat answers waiting once a task waits there", async () => {
  const [ana, from, , to] = await seats();
  const proxy = await Proxy.start(server().api, 0);
  try {
    const waiting = through(proxy.url, to).waitSeat(to, { seconds: 10 });
    await proxy.heard(1);
    const task = await opened(ana, from, to);

    const waited = await waiting;
    const other = await ana.waitSeat(to, { seconds: 0 }).catch((error: unknown) => error);

    assert.deepEqual([waited.waited, waited.seen[0]?.seat?.waiting], ["waiting", [task]]);
    assert.ok(refused(other, "not_holder"), String(other));
  } finally {
    await proxy.close();
  }
});

/**
 * A runtime that starts again at its seat reads there, in `held`, the tasks the one before it took
 * and left open, which a wait on the seat does not name, and pulls them to be shown them.
 *
 * Scenario: ana sends bo a task, which he takes; a new client of bo's takes his seat again, as a
 * new start does, waits on it for no time, reads it, and pulls what it holds into a turn.
 *
 * Expected behavior:
 * - the wait answers `not_ended`, with nothing waiting and nothing held;
 * - the read names the task as held, and the pull shows it, with what ana said.
 */
test("a runtime that starts again reads what its seat still holds", async () => {
  const [ana, from, before, to] = await seats();
  const task = await opened(ana, from, to);
  await before.take(to, task);
  const bo = server().client(principalOf(to));
  await bo.register(to);

  const waited = await bo.waitSeat(to, { seconds: 0 });
  const held = (await bo.read(to, { seat: to })).seat?.held ?? [];
  const shown = (await bo.pull(to, "u1", held)).shown;

  const seen = waited.seen[0]?.seat;
  assert.deepEqual([waited.waited, seen?.waiting, seen?.held], ["not_ended", [], []]);
  assert.deepEqual(held, [task]);
  assert.deepEqual(
    shown.map((one) => [one.task, one.message.text]),
    [[task, "status?"]],
  );
});

/**
 * A holder's wait on its task for a change is answered `changed` once the sender replies, and at
 * once where the reply came before the wait.
 *
 * Scenario: ana sends bo a task, which bo takes; bo asks on it with a time to reply by; bo waits
 * past one joined message and `input_required` for ten seconds, through a proxy, and once the
 * proxy has heard the wait, ana replies; then bo waits past one message again, after the reply.
 *
 * Expected behavior:
 * - the first wait answers `changed`, the task with two joined messages;
 * - the second answers `changed` at once.
 */
test("a holder's wait on its task is answered changed by a reply", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  await bo.send(to, from, "which?", { about: task, replyBy: 9_999_999_999 });
  const past = { joined: 1, position: "input_required", seconds: 10 } as const;
  const proxy = await Proxy.start(server().api, 0);
  try {
    const waiting = through(proxy.url, to).waitChanged(to, task, past);
    await proxy.heard(1);
    await ana.send(from, to, "this", { about: task });

    const first = await waiting;
    const again = await bo.waitChanged(to, task, past);

    assert.deepEqual([first.waited, first.seen[0]?.task?.joined_messages?.length], ["changed", 2]);
    assert.equal(again.waited, "changed");
  } finally {
    await proxy.close();
  }
});

/** The seconds a wait's request line asks for, or `undefined` where it states none. */
function asked(line: string): number | undefined {
  const seconds = /[?&]seconds=(?<seconds>\d+)/u.exec(line)?.groups?.["seconds"];
  return seconds === undefined ? undefined : Number(seconds);
}

/**
 * A wait whose connection drops is asked again for the whole seconds left of it, never its first
 * seconds again, so that it ends within its own time.
 *
 * Scenario: ana's task to bo is answered; she waits on it for 300 seconds through a proxy that
 * drops the first call, answering nothing, and passes the next to the server, which answers at
 * once, the task having ended.
 *
 * Expected behavior:
 * - the wait answers `ended`;
 * - the proxy heard two waits: the first for 300 seconds, the second for fewer, and for no fewer
 *   than 300 less the whole seconds the test took, rounded up;
 * - each of the same body.
 */
test("a wait of 300 s dropped asks for the seconds left", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  await bo.answer(to, task, "done");
  const proxy = await Proxy.start(server().api, 0);
  proxy.held = 1;
  try {
    const began = performance.now();

    const waited = await through(proxy.url, from, { pause: 10 }).waitTask(from, task, {
      seconds: 300,
    });

    const took = Math.ceil((performance.now() - began) / 1000);
    const [first, second] = proxy.lines.slice(0, 2).map((line) => asked(line));
    assert.equal(waited.waited, "ended");
    assert.equal(first, 300);
    assert.ok(second !== undefined && second < 300 && second >= 300 - took, String(second));
    assert.equal(proxy.bodies[0], proxy.bodies[1]);
  } finally {
    await proxy.close();
  }
});

/**
 * A wait given no seconds is a wait of sixty seconds, stated on its first attempt as on every
 * other.
 *
 * Scenario: ana's task to bo is answered; she waits on it through a proxy, giving no seconds, and
 * the server answers at once, the task having ended.
 *
 * Expected behavior:
 * - the wait answers `ended`;
 * - the first call the proxy heard, the wait, asks for 60 seconds.
 */
test("a wait given no seconds asks for sixty", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  await bo.answer(to, task, "done");
  const proxy = await Proxy.start(server().api, 0);
  try {
    const waited = await through(proxy.url, from).waitTask(from, task);

    assert.equal(waited.waited, "ended");
    assert.equal(asked(proxy.lines[0] ?? ""), 60);
  } finally {
    await proxy.close();
  }
});

/**
 * Seconds that are no whole number from 0 to 300 are refused before anything is sent, naming the
 * argument, as the server would refuse them.
 *
 * Scenario: ana waits on her own seat through a proxy, giving -1, 1.5, 301, `Infinity` and `NaN`
 * seconds in turn.
 *
 * Expected behavior:
 * - each wait fails `RangeError`, its message naming `seconds` and the value given;
 * - the proxy heard nothing.
 */
test("seconds that are no whole number from 0 to 300 are refused before sending", async () => {
  const [, ana] = await registered(server(), "ana");
  const proxy = await Proxy.start(server().api, 0);
  try {
    const client = through(proxy.url, ana);

    for (const seconds of [-1, 1.5, 301, Infinity, Number.NaN]) {
      // oxlint-disable-next-line no-await-in-loop -- each value is refused in turn, before sending
      await assert.rejects(
        client.waitSeat(ana, { seconds }),
        (error: unknown) =>
          error instanceof RangeError &&
          error.message.includes("`seconds`") &&
          error.message.includes(String(seconds)),
      );
    }

    assert.equal(proxy.lines.length, 0);
  } finally {
    await proxy.close();
  }
});

/**
 * A holder's wait states the position it saw as one value of the query, whatever it holds.
 *
 * Scenario: bo waits for a change on a task he holds through a proxy, stating a position that
 * holds `&` and `=`, for no seconds.
 *
 * Expected behavior:
 * - the request line states the position encoded, `position=input_required%26joined%3D9`, and no
 *   `joined=9` of its own.
 */
test("a holder's wait states the position it saw encoded", async () => {
  const [ana, from, bo, to] = await seats();
  const task = await opened(ana, from, to);
  await bo.take(to, task);
  const proxy = await Proxy.start(server().api, 0);
  try {
    const client = through(proxy.url, to);

    await client
      .waitChanged(to, task, { joined: 1, position: "input_required&joined=9", seconds: 0 })
      .catch((thrown: unknown) => thrown);

    const [line = ""] = proxy.lines;
    assert.ok(line.includes("position=input_required%26joined%3D9"), line);
    assert.ok(!line.includes("&joined=9"), line);
  } finally {
    await proxy.close();
  }
});
