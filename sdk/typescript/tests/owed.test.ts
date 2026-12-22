// SPDX-License-Identifier: Apache-2.0
/**
 * What a turn's failed pull owes, against a server whose clock is held, its calls read through a
 * proxy: a pull owes what it named once an attempt of it may have reached the plane, whatever then
 * ended the call (a refusal on a later attempt, a token that could not be had, an answer of no
 * shape, the caller's abort while the request was out), and its end pulls each again and hands
 * it back before any cursor or attend; a pull that sent nothing owes nothing. The caller's abort
 * is an `AbortController` the test aborts at a fixed point, never a timer.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import type { Client } from "../src/client.ts";
import { notTheShape, refused, unauthenticated, unreachable } from "../src/errors.ts";
import type { Served } from "../src/serve.ts";
import type { Turn } from "../src/turn.ts";
import type { Shown } from "../src/wire/signalled.ts";
import { Proxy, answered } from "./proxy.ts";
import { served } from "./served.ts";
import { beside, calls, minting, sent } from "./turns.ts";

const server = served(true);

/** Each task handed back, with the text of its message. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's shapes as JSON gives them
function textsOf(handed: readonly Shown[]): [string, unknown][] {
  return handed.map((shown) => [shown.task, shown.message.text]);
}

/** What a test of a failed pull reads: the turn's pull, what it threw, and the end that followed. */
interface Ended {
  readonly before: string[];
  readonly thrown: unknown;
  readonly handed: Shown[];
  readonly after: string[];
  readonly turn: Turn;
}

/**
 * Bo's turn at `at`, through `proxy`, his client's issuer `issuer`, pulls `tasks` with `signal`
 * and ends once the pull has failed, `during` running while the pull is out.
 */
async function ended(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the proxy, closed at the end
  proxy: Proxy,
  bo: Client,
  at: string,
  tasks: readonly string[],
  steps: { readonly signal?: AbortSignal; readonly during?: () => Promise<void> } = {},
): Promise<Ended> {
  const turn = bo.turn(at);
  try {
    const pulling = turn.pull(tasks, steps.signal === undefined ? {} : { signal: steps.signal });
    await steps.during?.();
    const thrown = await pulling.then(
      () => new Error("the pull was answered"),
      (error: unknown) => error,
    );
    const mark = proxy.bodies.length;
    const handed = await turn.end();
    return {
      before: proxy.bodies.slice(0, mark),
      thrown,
      handed,
      after: proxy.bodies.slice(mark),
      turn,
    };
  } finally {
    await proxy.close();
  }
}

/** A proxy before `running` that loses the first answer, answering `instead` in its place. */
async function losing(running: Served, instead = ""): Promise<Proxy> {
  const proxy = await Proxy.start(running.api, 1);
  proxy.instead = instead;
  return proxy;
}

/**
 * An attempt of a pull that reached the plane may have fetched what it named, so the pull owes
 * it, though a later attempt of the same call failed another way.
 *
 * Scenario: bo's turn pulls the first task through a proxy that loses the first answer; the
 * issuer throws at the next read; the caller catches it, and ends the turn.
 *
 * Expected behavior:
 * - the pull throws the issuer's very error;
 * - the end pulls the task again and hands it back, with ana's message, making no cursor and no
 *   attend, the turn still open.
 */
test("a pull whose answer was lost, then whose issuer throws, is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const down = new Error("the issuer is down");
  const proxy = await losing(server());
  const bo = beside(server(), proxy, at, minting(server(), new Map([[2, down]])));

  const { thrown, handed, after, turn } = await ended(proxy, bo, at, [task]);

  assert.equal(thrown, down);
  assert.deepEqual(textsOf(handed), [[task, "first"]]);
  assert.deepEqual(calls(after), [["pull", [task]]]);
  assert.equal(turn.ended, false);
});

/**
 * An abort ends a call as any error does: a pull whose earlier attempt may have reached the plane
 * owes what it named, though the caller aborted it.
 *
 * Scenario: bo's turn pulls the first task through a proxy that loses the first answer; the
 * caller aborts the pull at the issuer's next read; the caller catches the abort, and ends the
 * turn.
 *
 * Expected behavior:
 * - the pull throws the caller's very reason;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull whose answer was lost, then aborted, is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const stopped = new Error("the caller stopped");
  const controller = new AbortController();
  const proxy = await losing(server());
  const abort = (): void => {
    controller.abort(stopped);
  };
  const bo = beside(server(), proxy, at, minting(server(), new Map([[2, abort]])));

  const { thrown, handed, after } = await ended(proxy, bo, at, [task], {
    signal: controller.signal,
  });

  assert.equal(thrown, stopped);
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(after), [["pull", [task]]]);
});

/**
 * An abort that comes while the client waits for an attempt's answer ends a pull whose request
 * reached the plane, so the pull owes what it named, though its first attempt was its only one.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call on and holds the
 * server's answer; once the server has answered, the caller aborts the pull, catches the abort,
 * and ends the turn.
 *
 * Expected behavior:
 * - the pull throws the caller's very reason, after the one call;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull aborted while its answer is awaited is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const stopped = new Error("the caller stopped");
  const controller = new AbortController();
  const proxy = await Proxy.start(server().api, 0);
  const gate = Promise.withResolvers<void>();
  proxy.gate = gate.promise;
  const bo = beside(server(), proxy, at);

  const { thrown, before, handed, after } = await ended(proxy, bo, at, [task], {
    signal: controller.signal,
    during: async () => {
      await proxy.answered(1);
      controller.abort(stopped);
      gate.resolve();
    },
  });

  assert.equal(thrown, stopped);
  assert.deepEqual(calls(before), [["pull", [task]]]);
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(after), [["pull", [task]]]);
});

/**
 * Bo's turn pulls the first task through a proxy that passes the call on and answers `instead` in
 * its place, his issuer doing at each read what `reads` holds; the pull throws what `raising`
 * knows, and the end pulls the task again and hands it back, making no cursor and no attend.
 */
async function passedOn(
  instead: string,
  reads: ReadonlyMap<number, Error>,
  raising: (error: unknown) => boolean,
): Promise<void> {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const proxy = await losing(server(), instead);
  const bo = beside(server(), proxy, at, minting(server(), reads));

  const { thrown, before, handed, after } = await ended(proxy, bo, at, [task]);

  assert.ok(raising(thrown), String(thrown));
  assert.deepEqual(calls(before), [["pull", [task]]]);
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(after), [["pull", [task]]]);
}

/**
 * An attempt answered with anything but a refusal or a 401 was sent and may have reached the
 * plane, so the pull owes what it named, whatever then ended it: so a 200 holding no `pull`.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
 * in its place a 200 of `{}`; the caller catches what the pull throws, and ends the turn.
 *
 * Expected behavior:
 * - the pull throws `NotTheShape`;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull answered a 200 of no pull after the call was passed on is owed to the duty", async () => {
  await passedOn(answered("200 OK", "application/json", "{}"), new Map(), notTheShape);
});

/** Whether `error` is `NotTheShape` of status 200 and the body `null`. */
function nulled(error: unknown): boolean {
  return notTheShape(error) && error.status === 200 && error.body === "null";
}

/**
 * A 200 whose body is no JSON object answers an attempt the plane may have taken, so the pull owes
 * what it named: the answer is judged after the cell is set.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
 * in its place a 200 of `null`; the caller catches what the pull throws, and ends the turn.
 *
 * Expected behavior:
 * - the pull throws `NotTheShape`, of status 200 and the body `null`;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull answered a 200 of null after the call was passed on is owed to the duty", async () => {
  await passedOn(answered("200 OK", "application/json", "null"), new Map(), nulled);
});

/**
 * A redirect answers an attempt that was sent and may have reached the plane, so the pull owes
 * what it named.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
 * in its place a 302; the caller catches what the pull throws, and ends the turn.
 *
 * Expected behavior:
 * - the pull throws `NotTheShape`;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull answered a redirect after the call was passed on is owed to the duty", async () => {
  await passedOn(answered("302 Found", "text/plain", ""), new Map(), notTheShape);
});

/**
 * A transient problem answers an attempt that may have reached the plane, so the pull owes what
 * it named, though the next attempt sends nothing.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
 * in its place a 503 problem of code `transient`; the issuer throws at its next read; the caller
 * catches it, and ends the turn.
 *
 * Expected behavior:
 * - the pull throws the issuer's very error;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull answered a transient 503 after the call was passed on is owed to the duty", async () => {
  const down = new Error("the issuer is down");
  const busy = answered(
    "503 Service Unavailable",
    "application/problem+json",
    JSON.stringify({ status: 503, code: "transient", reason: "busy" }),
  );
  await passedOn(busy, new Map([[2, down]]), (error) => error === down);
});

/**
 * A 200 whose `pull` shows nothing the client can read ends a pull the plane answered, so the
 * pull owes what it named, as one answered with no `pull` does.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
 * in its place a 200 of `{"pull": {}}`; the caller catches what the pull throws, and ends the
 * turn.
 *
 * Expected behavior:
 * - the pull throws `NotTheShape`, of status 200;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull answered 200 with a pull that shows nothing is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const proxy = await losing(server(), answered("200 OK", "application/json", '{"pull": {}}'));
  const bo = beside(server(), proxy, at);

  const { thrown, before, handed, after } = await ended(proxy, bo, at, [task]);

  assert.ok(notTheShape(thrown) && thrown.status === 200, String(thrown));
  assert.deepEqual(calls(before), [["pull", [task]]]);
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(after), [["pull", [task]]]);
});

/**
 * Only munus's own refusal says that its attempt moved nothing: another service's problem says
 * nothing of munus, so a pull it ends owes what it named. The Python client takes any problem
 * whose status a refusal has as a refusal, and owes nothing there.
 *
 * Scenario: bo's turn pulls the first task through a proxy that passes the call to nothing, never
 * reaching munus, and answers in its place a 403 problem that is not the wire's; the caller catches
 * what the pull throws, and ends the turn.
 *
 * Expected behavior:
 * - the pull throws `NotTheShape`, of status 403;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull answered by another service's 403 problem is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const proxy = await Proxy.start(server().api, 0);
  proxy.held = 1;
  proxy.instead = answered(
    "403 Forbidden",
    "application/problem+json",
    JSON.stringify({ type: "about:blank", title: "Forbidden", status: 403 }),
  );
  const bo = beside(server(), proxy, at);

  const { thrown, handed, after } = await ended(proxy, bo, at, [task]);

  assert.ok(notTheShape(thrown) && thrown.status === 403, String(thrown));
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(after), [["pull", [task]]]);
});

/**
 * A pull owes what it named once an attempt of it may have reached the plane, whatever then ended
 * the call: so too a second 401.
 *
 * Scenario: bo's issuer gives the server's own token, then twice one the server never issued,
 * then its own again; his turn pulls the first task through a proxy that loses the first answer,
 * and ends.
 *
 * Expected behavior:
 * - the pull throws `Unauthenticated`;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull whose answer was lost, then answered 401 twice, is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const unissued = "not-issued-by-this-server";
  const proxy = await losing(server());
  const reads = new Map([
    [2, unissued],
    [3, unissued],
  ]);
  const bo = beside(server(), proxy, at, minting(server(), reads));

  const { thrown, handed, after } = await ended(proxy, bo, at, [task]);

  assert.ok(unauthenticated(thrown), String(thrown));
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(after), [["pull", [task]]]);
});

/**
 * A refusal says only that its own attempt fetched nothing: an earlier attempt of the same call,
 * whose answer was lost, may have fetched what it named.
 *
 * Scenario: bo's turn pulls both tasks through a proxy that loses the first answer; ana cancels
 * the second before the next attempt, which is refused `not_held`; the turn ends.
 *
 * Expected behavior:
 * - the pull is refused `not_held`;
 * - the end pulls both, refused; the first alone, answered; the second alone, refused, and given
 *   up; it hands back the first, with ana's message.
 */
test("a pull refused after an attempt whose answer was lost is owed to the duty", async () => {
  const { ana, from, at, tasks } = await sent(server());
  const [first = "", second = ""] = tasks;
  const proxy = await losing(server());
  const cancel = async (): Promise<void> => {
    await ana.act({ act: "cancel", as: { seat: from }, declared: [["task", second]] });
  };
  const bo = beside(server(), proxy, at, minting(server(), new Map([[2, cancel]])));

  const { thrown, handed, after } = await ended(proxy, bo, at, [first, second]);

  assert.ok(refused(thrown, "not_held"), String(thrown));
  assert.deepEqual(calls(after), [
    ["pull", [first, second]],
    ["pull", [first]],
    ["pull", [second]],
  ]);
  assert.deepEqual(textsOf(handed), [[first, "first"]]);
});

/**
 * A pull that came to no answer at all may have fetched what it named, though no attempt of it was
 * ever sent, and owes it as one whose answers were lost does.
 *
 * Scenario: bo's turn pulls the first task through a proxy that has stopped, so every attempt's
 * connection is refused until the client's deadline; a proxy then listens at that port again, and
 * the turn ends. It counts on the port the stopped proxy leaves staying free until the test listens
 * there again, which nothing holds: another listener on the machine that takes it meanwhile fails
 * the test, at the listen or at what the pull is answered, never silently.
 *
 * Expected behavior:
 * - the pull comes to no answer, `Unreachable`;
 * - the end pulls the task again and hands it back, making no cursor and no attend.
 */
test("a pull whose every connection was refused is owed to the duty", async () => {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const stopped = await Proxy.start(server().api, 0);
  await stopped.close();
  const bo = beside(server(), stopped, at);
  const turn = bo.turn(at);

  await assert.rejects(turn.pull([task]), unreachable);
  const proxy = await Proxy.start(server().api, 0, undefined, Number(new URL(stopped.url).port));
  let handed: Shown[];
  try {
    handed = await turn.end();
  } finally {
    await proxy.close();
  }

  assert.deepEqual(stopped.bodies, []);
  assert.deepEqual(
    handed.map((shown) => shown.task),
    [task],
  );
  assert.deepEqual(calls(proxy.bodies), [["pull", [task]]]);
});

/**
 * Bo's issuer does `first` at its first read, then gives the server's own token; his turn pulls the
 * first task through a proxy with `signal`, and ends: the pull throws `down`, the proxy passed no
 * call, and the end makes the attend alone, the turn ended.
 */
async function sentNothing(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- an error, thrown as it is
  first: Error | (() => void),
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- an error, compared as it is
  down: Error,
  signal?: AbortSignal,
): Promise<void> {
  const { at, tasks } = await sent(server());
  const [task = ""] = tasks;
  const proxy = await Proxy.start(server().api, 0);
  const bo = beside(server(), proxy, at, minting(server(), new Map([[1, first]])));

  const { thrown, before, handed, after, turn } = await ended(
    proxy,
    bo,
    at,
    [task],
    signal === undefined ? {} : { signal },
  );

  assert.equal(thrown, down);
  assert.deepEqual(before, []);
  assert.deepEqual(handed, []);
  assert.deepEqual(calls(after), [["attend", [turn.name]]]);
  assert.equal(turn.ended, true);
}

/**
 * A pull that sent nothing fetched nothing, and owes nothing.
 *
 * Scenario: bo's issuer throws at its first read, then gives the server's own token; his turn
 * pulls the first task through a proxy, and ends.
 *
 * Expected behavior:
 * - the pull throws that very error, and the proxy passed no call;
 * - the end makes the attend alone, and the turn has ended.
 */
test("a pull whose issuer throws before anything is sent owes nothing", async () => {
  const down = new Error("the issuer is down");
  await sentNothing(down, down);
});

/**
 * A pull the caller aborted before anything was sent owes nothing, an abort as any error.
 *
 * Scenario: bo's issuer, at its first read, aborts the pull's call, then gives the server's own
 * token; his turn pulls the first task through a proxy, and ends.
 *
 * Expected behavior:
 * - the pull throws the caller's very reason, and the proxy passed no call;
 * - the end makes the attend alone, and the turn has ended.
 */
test("a pull whose issuer aborts the call before anything is sent owes nothing", async () => {
  const down = new Error("the caller stopped");
  const controller = new AbortController();
  const abort = (): void => {
    controller.abort(down);
  };
  await sentNothing(abort, down, controller.signal);
});
