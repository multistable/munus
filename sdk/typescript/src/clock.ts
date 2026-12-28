// SPDX-License-Identifier: Apache-2.0
/**
 * The held clock of a server that `./serve` started: the one call that moves it and reads it, what a
 * move to the past says, and what a call that failed does. It names nothing of Node's, and only
 * `serve.ts` imports it.
 */

import { NotTheShape, Refused, Unreachable, refused } from "./errors.ts";
import { WAITS, object } from "./printed.ts";
import type { Line } from "./printed.ts";
import type { Problem } from "./wire/problem.ts";

/** The server whose clock is called. */
export interface Clocked {
  readonly api: string;
  readonly token: string;
  /** Whether it was started with its clock held. */
  readonly held: boolean;
  /** Whether it was stopped. */
  stopped(): boolean;
  /** How the program ended, waited for `longest` milliseconds, or `undefined` where it runs. */
  ended(longest: number): Promise<string | undefined>;
}

/** Whether `said`, the object a server answered, is the wire's problem. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- an object JSON gave, only read
function isProblem(said: Line): said is Line & Problem {
  return (
    ["type", "title", "code", "reason", "fix"].every((name) => typeof said[name] === "string") &&
    typeof said["details"] === "object" &&
    said["details"] !== null
  );
}

/** What `error`, which ended a `fetch`, says: Node keeps the system's words in its `cause`. */
function whyOf(error: unknown): string {
  if (!(error instanceof Error)) {
    return String(error);
  }
  if (error.name === "TimeoutError") {
    return "timed out";
  }
  return error.cause instanceof Error ? error.cause.message : error.message;
}

/**
 * What a call that failed by `error` throws: how the program ended, where it has, and else that the
 * server gave no whole answer. A connection refused or dropped may come a moment before the end that
 * caused it, which is waited for; a server that let the call time out is not.
 */
async function unanswered(server: Clocked, error: unknown): Promise<Error> {
  const why = whyOf(error);
  const ended = await server.ended(why === "timed out" ? 0 : WAITS.ends);
  return ended === undefined
    ? new Unreachable(`the server gave no whole answer to a call of its clock: ${why}`)
    : new Error(`the server has ended: ${ended}`);
}

/**
 * Sends the move of `server`'s held clock to `to`, and answers the time it then holds: the one it
 * held, where `to` is not after it, so that a move to 0 reads it. Rejects with an `Error` where the
 * clock is not held, where the server was stopped, and where it has ended, saying how; with
 * `Refused` where the server refuses `to`; with `Unreachable` where one that runs gives no whole
 * answer; and with `NotTheShape` where what answers is no munus.
 */
export async function clock(server: Clocked, to: number): Promise<number> {
  if (!server.held) {
    throw new Error("the server does not hold its clock: it was started without `held: true`");
  }
  if (server.stopped()) {
    throw new Error("the server was stopped, and holds no clock");
  }
  let status: number;
  let text: string;
  try {
    const answer = await fetch(`${server.api}/v1/clock`, {
      method: "POST",
      headers: { authorization: `Bearer ${server.token}`, "content-type": "application/json" },
      body: JSON.stringify({ to: String(to) }),
      redirect: "manual",
      signal: AbortSignal.timeout(WAITS.moves),
    });
    [status, text] = [answer.status, await answer.text()];
  } catch (error) {
    throw await unanswered(server, error);
  }
  const said = object(text);
  if (status !== 200 && isProblem(said)) {
    throw new Refused(said);
  }
  if (status !== 200 || typeof said["now"] !== "string") {
    // Its own words would ask for the client's URL, which `serve` read and no caller gave.
    throw Object.assign(new NotTheShape(status, text), {
      fix: "See that what answers at `served.api` is the munus that `serve` started: this answer to a call of its clock is none of its shapes.",
    });
  }
  return Number(said["now"]);
}

/**
 * Moves `server`'s held clock forward to `to`, and answers the time it holds, which is `to`. Rejects
 * with `RangeError` where `to` is before the time it holds, which it leaves as it is, and else as
 * `clock` does. The server's answer tells one from the other, but for a `to` it takes for no time, as
 * one before 1970: that one is held to the clock, read for it.
 */
export async function moved(server: Clocked, to: number): Promise<number> {
  let now: number;
  try {
    now = await clock(server, to);
  } catch (error) {
    if (!refused(error)) {
      throw error;
    }
    now = await clock(server, 0);
    if (!(to < now)) {
      throw error;
    }
  }
  if (now > to) {
    throw new RangeError(
      `the held clock is at ${now} and only moves forward: \`to\` is ${to}, and \`now()\` reads the clock`,
    );
  }
  return now;
}
