// SPDX-License-Identifier: Apache-2.0
/**
 * The held clock of a test's munus, `Served.moved` and `Served.now`: what each answers, and what a
 * call that failed says of the server.
 */

import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer } from "node:net";
import type { Server, Socket } from "node:net";
import { test } from "node:test";
import type { TestContext } from "node:test";

import { MunusError, notTheShape, refused, unreachable } from "../src/errors.ts";
import { serve } from "../src/serve.ts";
import type { Served } from "../src/serve.ts";
import {
  MUNUS,
  NOWHERE,
  READY,
  RUNS_ON,
  folderOf,
  said,
  servedTo,
  serving,
  shortened,
} from "./programs.ts";

/** What `promise` rejects with; it is an error of the test's that it does not. */
async function thrown(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
  } catch (error) {
    return error;
  }
  throw new Error("the call was answered");
}

/** `READY`, at a port of this machine that was free a moment ago: a call of it is refused. */
async function readyNowhere(): Promise<string> {
  const server = createServer();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const ready = readyAt(server);
  server.close();
  await once(server, "close");
  return ready;
}

/** `READY`, at the port `server` listens on. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a server, whose port is read
function readyAt(server: Server): string {
  const address = server.address();
  assert.ok(typeof address === "object" && address !== null);
  return READY.replaceAll(NOWHERE, `http://127.0.0.1:${address.port}`);
}

/** A program that says it is ready at a port where the test takes connections, `takes` each. */
async function taken(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test, which undoes it
  t: TestContext,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a connection, answered
  takes?: (call: Socket) => void,
): Promise<string> {
  const calls: Socket[] = [];
  const server = createServer((call) => {
    calls.push(call);
    takes?.(call);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => {
    server.close();
    for (const call of calls) {
      call.destroy();
    }
  });
  return serving(`${readyAt(server)}; ${RUNS_ON}`);
}

/**
 * A held clock moves forward to where a test moves it, and stands still otherwise; a move to the past
 * is refused, and moves nothing.
 *
 * Scenario: a server whose clock is held, moved a minute on, to the same time again, then to a second
 * before, to 0, and to -1, which the server takes for no time.
 *
 * Expected behavior:
 * - each of the first two moves answers the time a minute on, which `now` reads after;
 * - the others reject with `RangeError`, the words asserted whole, and the clock holds what it held.
 */
test("the held clock is read and a move to the past is refused", async (t) => {
  folderOf(t);
  const served = await servedTo(t, { program: MUNUS, held: true });
  const began = await served.now();

  const answered = [
    await served.moved(began + 60),
    await served.moved(began + 60),
    await served.now(),
  ];
  const past = [began + 59, 0, -1];
  const words = [
    await said(served.moved(began + 59)),
    await said(served.moved(0)),
    await said(served.moved(-1)),
  ];
  answered.push(await served.now());

  assert.deepEqual(
    answered,
    answered.map(() => began + 60),
  );
  assert.deepEqual(
    words,
    past.map(
      (to) =>
        `RangeError: the held clock is at ${began + 60} and only moves forward: \`to\` is ${to}, and \`now()\` reads the clock`,
    ),
  );
});

/**
 * A move that the server refuses rejects with the refusal of its reason, and moves nothing.
 *
 * Scenario: a server whose clock is held; a move past the year 9999, one to half a second, and one
 * to no number.
 *
 * Expected behavior:
 * - each rejects with `Refused`, of the reason `malformed`, and the clock holds what it held.
 */
test("a move the server refuses rejects with its refusal", async (t) => {
  folderOf(t);
  const served = await servedTo(t, { program: MUNUS, held: true });
  const began = await served.now();

  const errors = [
    await thrown(served.moved(253_402_300_800)),
    await thrown(served.moved(began + 0.5)),
    await thrown(served.moved(Number.NaN)),
  ];

  assert.deepEqual(
    errors.map((error) => refused(error, "malformed")),
    [true, true, true],
  );
  assert.equal(await served.now(), began);
});

/** What a move and a read each say, where both say `text`. */
function twice(text: string): string[] {
  return [text, text];
}

/** What a call of a clock that is not held says. */
const NOT_HELD = "Error: the server does not hold its clock: it was started without `held: true`";

/** What a move and a read of the clock of `served` each reject with. */
async function asked(served: Pick<Served, "moved" | "now">): Promise<string[]> {
  return [await said(served.moved(2_000_000_000)), await said(served.now())];
}

/** What they say of a server of `program`, before its stop and after. */
async function askedTwice(program: string): Promise<string[][]> {
  const served = await serve({ program, held: true });
  const before = await asked(served);
  await served.stop();
  return [before, await asked(served)];
}

/**
 * A move and a read of the clock of a server that has ended say how it ended; after a stop, that it
 * was stopped.
 *
 * Scenario: a program that says it is ready and then fails, and one that is killed; the clock of
 * each moved and read, before its stop and after.
 *
 * Expected behavior:
 * - `moved` and `now` each reject with an `Error`, the words asserted whole, before the stop and
 *   after, and the stop rejects nothing.
 */
test("a clock of a server that has ended says how it ended", async (t) => {
  folderOf(t);
  const [fails, killed] = [serving(`${READY}; exit 4`), serving(`${READY}; kill -9 $$`)];
  const words = [...(await askedTwice(fails)), ...(await askedTwice(killed))];

  const stopped = twice("Error: the server was stopped, and holds no clock");
  assert.deepEqual(words, [
    twice(`Error: the server has ended: \`${fails}\` ended with code 4`),
    stopped,
    twice(`Error: the server has ended: \`${killed}\` was ended by signal 9`),
    stopped,
  ]);
});

/**
 * A call of the clock refused a moment before the server ends says how it ended.
 *
 * Scenario: a program that says it is ready at an address where nothing listens, and fails with 4
 * three tenths of a second later; its clock is read at once.
 *
 * Expected behavior:
 * - `now` rejects with an `Error`, its words asserted whole.
 */
test("a move of a server about to end says how it ended", async (t) => {
  folderOf(t);
  const program = serving(`${await readyNowhere()}; sleep 0.3; exit 4`);
  const served = await servedTo(t, { program, held: true });

  assert.equal(
    await said(served.now()),
    `Error: the server has ended: \`${program}\` ended with code 4`,
  );
});

/**
 * A server that runs and does not answer a move is said to give no answer, once the move has waited
 * its longest.
 *
 * Scenario: a program that says it is ready and runs on, first at an address where nothing listens,
 * its end waited for a tenth of a second; then at one where the test takes the call's connection and
 * holds it, saying nothing, its answer waited for as long, and its end for thirty seconds: it is
 * read, then moved.
 *
 * Expected behavior:
 * - `now` rejects with `Unreachable` for each, its words asserted: refused, then timed out, that
 *   within three seconds, as a server that let a move time out is not waited for to end;
 * - `moved` rejects as `now` does, within those three seconds;
 * - the test was sent no more than the two calls: a move that is not answered is not followed by a
 *   read. It counts what holds a call, as Node 22 opens a connection more after one that timed out.
 */
test("a clock whose server gives no answer is unreachable", async (t) => {
  folderOf(t);
  shortened(t, { ends: 100 });
  const nowhere = await serve({
    program: serving(`${await readyNowhere()}; ${RUNS_ON}`),
    held: true,
  });
  const refusing = await thrown(nowhere.now());
  await nowhere.stop();
  let calls = 0;
  const program = await taken(t, (call) => {
    call.once("data", () => {
      calls += 1;
    });
  });
  const silent = await serve({ program, held: true });
  shortened(t, { ends: 30_000, moves: 100 });
  const began = performance.now();
  const late = await thrown(silent.now());
  const unmoved = await said(silent.moved(2_000_000_000));
  const took = performance.now() - began;
  await silent.stop();

  const why = "the server gave no whole answer to a call of its clock:";
  assert.ok(unreachable(refusing) && unreachable(late));
  assert.match(refusing.message, new RegExp(`^${why} connect ECONNREFUSED`, "u"));
  assert.equal(late.message, `${why} timed out`);
  assert.equal(unmoved, `Unreachable: ${why} timed out`);
  assert.ok(took < 3000, String(took));
  assert.ok(calls <= 2, String(calls));
});

/**
 * A call of the clock that something other than munus answers fails in words of its own, since its
 * caller gave no URL: `serve` read it.
 *
 * Scenario: a program that says it is ready and runs on, and at the address it said another
 * program's answer: a redirect to a page of its own, which would be handed the call and its token; a
 * page not found; then an object that holds no time.
 *
 * Expected behavior:
 * - `now` rejects with `NotTheShape`, of the answer's status, 302, 404 and then 200: the redirect is
 *   not followed;
 * - its `fix` says to see what answers at `served.api`, and nothing of a URL to give.
 */
test("a clock whose answer is not munus's says to see what answers", async (t) => {
  folderOf(t);
  const pages = [
    "302 Found\r\nlocation: /elsewhere\r\ncontent-length: 0\r\n\r\n",
    "404 Not Found\r\ncontent-length: 0\r\n\r\n",
    "200 OK\r\ncontent-length: 2\r\n\r\n{}",
  ];
  const program = await taken(t, (call) => {
    call.once("data", () => {
      call.end(`HTTP/1.1 ${pages.shift()}`);
    });
  });
  const served = await servedTo(t, { program, held: true });

  const errors = [
    await thrown(served.now()),
    await thrown(served.now()),
    await thrown(served.now()),
  ];

  const fix =
    "See that what answers at `served.api` is the munus that `serve` started: this answer to a call of its clock is none of its shapes.";
  assert.deepEqual(
    errors.map((error) =>
      notTheShape(error) && error instanceof MunusError ? [error.status, error.fix] : error,
    ),
    [
      [302, fix],
      [404, fix],
      [200, fix],
    ],
  );
});

/**
 * A server that does not hold its clock says so to a move and to a read of it.
 *
 * Scenario: a server started without `held`.
 *
 * Expected behavior:
 * - `moved` and `now` each reject with an `Error`, the words asserted whole.
 */
test("a clock that is not held is neither moved nor read", async (t) => {
  folderOf(t);
  const served = await servedTo(t, { program: MUNUS });

  assert.deepEqual(await asked(served), twice(NOT_HELD));
});
