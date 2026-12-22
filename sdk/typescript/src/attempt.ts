// SPDX-License-Identifier: Apache-2.0
/**
 * One attempt of a call over `fetch`, and the verdict over a call's attempts, as the Python
 * client's `client.py` gives them: an act is sent until an answer says whether it was recorded,
 * else it is unsure (`sent`); a read or a signal until an answer comes (`called`). Each attempt
 * sends the same bytes; a first 401 reads the token again and is sent once more at once; an answer
 * that is not sure, or no whole answer, is sent again after a pause that doubles, no sooner than
 * its `Retry-After` asks, until the call's deadline.
 *
 * Where no answer came, `missed` sorts what Node says of it. An attempt's own time is `timeout`
 * and what the server holds a wait; `fetch` does not say when it has connected, so a server that
 * takes no connection is waited on for both.
 */

import { Refused, Unauthenticated, Unreachable, Unsure, NotTheShape } from "./errors.ts";
import { Missed, missed } from "./missed.ts";
import { REASONS } from "./reasons.ts";
import type { Retry } from "./retry.ts";
import type { Problem } from "./wire/problem.ts";
import type { Receipt } from "./wire/receipt.ts";

/** What a call answers in, as its `accept` header states: its shape, or a problem. */
const ACCEPTED = "application/json, application/problem+json";

/** The type of an answer that is the wire's problem (RFC 9457). */
const PROBLEM = "application/problem+json";

/**
 * The status of the plane's own refusal of an act, which the server gives once it has read the
 * act's id: its decision on that id, whatever an attempt before it did, where its problem is the
 * wire's refusal (`planes`); a 409 of anything in front of the server has read no id.
 */
const PLANE = 409;

/**
 * The longest token a call carries, in bytes: 8 KiB, far past any issuer's. A server reads a
 * call's head into 16 KiB and answers 431 past it; a token past this is refused before anything is
 * sent, so that an act is never left unsure by it.
 */
export const LONGEST_TOKEN: number = 8 * 1024;

/**
 * The ports the Fetch standard blocks (`fetch.spec.whatwg.org/#port-blocking`), which `fetch`
 * refuses before connecting: a server on one cannot be called.
 */
const BLOCKED: ReadonlySet<number> = new Set([
  1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102,
  103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465,
  512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993,
  995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668,
  6669, 6679, 6697, 10080,
]);

/** A server's URL as the client takes it: `http://` to this machine, by the text alone. */
const SERVER = /^http:\/\/(?:127\.0\.0\.1|\[::1\]|localhost)(?::(?<port>\d{1,5}))?\/?$/u;

/** The settings of a client that each attempt reads, times in milliseconds. */
export interface Calling {
  /** The server's origin, `http://<host>:<port>`, which every route is under. */
  readonly origin: string;
  readonly token: () => string | Promise<string>;
  readonly principal: string | undefined;
  readonly space: string;
  readonly timeout: number;
  readonly deadline: number;
  readonly pause: number;
  readonly longest: number;
}

/**
 * Whether a call may have reached the plane: set once an attempt of it may have, and never unset,
 * whatever then ends the call. A turn's pull reads it, since such a pull may have fetched what it
 * named; nothing else keeps it.
 */
export interface Reached {
  reached: boolean;
}

/** What an attempt came to: its status, the problem or the answer it carries, and the pause asked. */
interface Answered {
  readonly status: number;
  readonly problem: Problem | undefined;
  readonly answer: unknown;
  /** The pause its `Retry-After` asks before the next attempt, in milliseconds; 0 where none. */
  readonly asked: number;
  /** The answer's body, as it came. */
  readonly text: string;
  /**
   * Whether the answer is a problem of another service: typed a problem, an object whose `status`
   * is the answer's, and not the wire's problem.
   */
  readonly foreign: boolean;
}

/**
 * The origin of `server`, `http://<host>:<port>`: a URL `http://<host>[:<port>]` whose host is
 * `127.0.0.1`, `[::1]` or `localhost`, port 80 where it names none. Throws `RangeError` for any
 * other text, for a port that is not from 1 to 65535, saying what a server is and nothing of the
 * text, which may hold a secret; and for a port that `fetch` refuses to call, naming it.
 */
export function origin(server: string): string {
  const matched = SERVER.exec(server);
  const port = Number(matched?.groups?.["port"] ?? "80");
  if (matched === null || port < 1 || port > 65_535) {
    throw new RangeError(
      "a server is `http://<host>[:<port>]` on this machine, its host `127.0.0.1`, `[::1]` or `localhost`, with no user, path, query or fragment",
    );
  }
  if (BLOCKED.has(port)) {
    throw new RangeError(
      `the port ${port} is one \`fetch\` refuses to call, as the Fetch standard blocks it: serve munus on another`,
    );
  }
  return `${server.replace(/(?::\d+)?\/?$/u, "")}:${port}`;
}

/**
 * What `authorization` says with `token`, the white space round it left out, as a file that holds
 * one ends in a newline. Throws `RangeError` for a token a header cannot carry, or one past
 * `LONGEST_TOKEN` bytes, saying why and nothing of the token.
 */
function bearer(token: string): string {
  const trimmed = token.trim();
  if (!/^[!-~]*$/u.test(trimmed)) {
    throw new RangeError(
      "the token holds a space, a control character or one beyond ASCII, which a header cannot carry",
    );
  }
  if (trimmed.length > LONGEST_TOKEN) {
    throw new RangeError(`the token is longer than the ${LONGEST_TOKEN} bytes a call carries`);
  }
  return `Bearer ${trimmed}`;
}

/** The pause in milliseconds that a `Retry-After` of whole seconds asks for; 0 where it asks none. */
function retryAfter(header: string | null): number {
  return header !== null && /^\d+$/u.test(header) ? Number(header) * 1000 : 0;
}

/** Whether the caller's `signal` has aborted, read afresh at each call. */
function aborted(signal: AbortSignal | undefined): boolean {
  return signal?.aborted === true;
}

/**
 * One attempt of `body` on `route`, given the client's timeout and `hold`, the milliseconds the
 * server may hold it: its status, the problem or the answer it carries, and the pause asked.
 * Throws `Missed` where no whole answer came; the caller's reason where the caller aborted it once
 * it had gone; and `Unsent` where it sent nothing: the token could not be read or sent, or the
 * caller aborted before. A problem is the wire's alone (`isProblem`); any other answer is carried
 * as an answer, of another shape, and one typed a problem whose `status` is the answer's as
 * another service's problem (`foreign`). `flying`, where given, is set immediately before `fetch`
 * is called: from there on, whatever ends the attempt, it may have reached the server.
 */
async function attempted(
  calling: Calling,
  route: string,
  body: string,
  hold: number,
  signal: AbortSignal | undefined,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the attempt sets
  flying?: Reached,
): Promise<Answered> {
  let authorization: string;
  try {
    authorization = bearer(await calling.token());
  } catch (error) {
    throw new Unsent(
      error instanceof RangeError ? error.message : "the token could not be read",
      error,
    );
  }
  if (aborted(signal)) {
    throw new Unsent("the caller aborted the call", signal?.reason);
  }
  const headers: Record<string, string> = {
    authorization,
    "content-type": "application/json",
    accept: ACCEPTED,
  };
  if (calling.principal !== undefined) {
    headers["munus-principal"] = calling.principal;
  }
  const limit = calling.timeout + hold;
  const bounded = AbortSignal.timeout(limit);
  const url = `${calling.origin}/v1/spaces/${encodeURIComponent(calling.space)}/${route}`;
  const init = { method: "POST", headers, body, redirect: "manual" } as const;
  let text: string;
  let response: Response;
  try {
    if (flying !== undefined) {
      flying.reached = true;
    }
    response = await fetch(url, {
      ...init,
      signal: signal === undefined ? bounded : AbortSignal.any([signal, bounded]),
    });
    text = await response.text();
  } catch (error) {
    if (aborted(signal)) {
      throw signal?.reason;
    }
    throw missed(error, limit);
  }
  const pause = retryAfter(response.headers.get("retry-after"));
  let value: unknown;
  try {
    value = text === "" ? undefined : JSON.parse(text);
  } catch {
    const answered = { status: response.status, answer: undefined, asked: pause, text };
    return { ...answered, problem: undefined, foreign: false };
  }
  const { status } = response;
  const answered = { status, asked: pause, text };
  const typed =
    (response.headers.get("content-type") ?? "").startsWith(PROBLEM) &&
    typeof value === "object" &&
    value !== null &&
    Reflect.get(value, "status") === status;
  if (typed && isProblem(value)) {
    return { ...answered, problem: value, answer: undefined, foreign: false };
  }
  return { ...answered, problem: undefined, answer: value, foreign: typed };
}

/**
 * Whether `value` is the wire's problem: an object whose `status` is a number, whose `type`,
 * `title`, `code`, `reason` and `fix` are texts, and whose `details` is an object. A problem of
 * another service, which has none of these but the first two, is not.
 */
function isProblem(value: unknown): value is Problem {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return false;
  }
  const texts = (["type", "title", "code", "reason", "fix"] as const).every(
    (field) => typeof Reflect.get(value, field) === "string",
  );
  const details: unknown = Reflect.get(value, "details");
  const status: unknown = Reflect.get(value, "status");
  return texts && typeof status === "number" && typeof details === "object" && details !== null;
}

/**
 * Whether `problem` is the plane's refusal of the act: a reason the registry knows; a problem
 * of anything in front of the server, of a reason the client was not built with, is not.
 */
function planes(problem: Problem): boolean {
  return Object.hasOwn(REASONS, problem.reason);
}

/**
 * An attempt that sent nothing: the token could not be read or sent, or the caller aborted before
 * the call went. `cause` is what stopped it: the issuer's error, the token's `RangeError`, or the
 * caller's reason.
 */
class Unsent extends Error {
  constructor(why: string, cause: unknown) {
    super(why, { cause });
  }
}

/** Waits `ms`, or rejects with the caller's reason once `signal` aborts. */
function paused(ms: number, signal: AbortSignal | undefined): Promise<void> {
  return new Promise((resolve, reject) => {
    const ended = (): void => {
      clearTimeout(timer);
      // oxlint-disable-next-line typescript/prefer-promise-reject-errors -- the caller's own reason, as `fetch` rejects with it
      reject(signal?.reason);
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", ended);
      resolve();
    }, ms);
    if (signal?.aborted === true) {
      ended();
    }
    signal?.addEventListener("abort", ended, { once: true });
  });
}

/** Where an act's call stands between attempts: what may have landed, and why it is not sure. */
interface Standing {
  /** Whether an attempt, or a call before this one, may have landed. */
  readonly maybe: boolean;
  /** Why the call is not sure yet. */
  readonly why: string;
  /** Whether the token was read again after a first 401. */
  readonly renewed: boolean;
  /** Whether the next attempt is made at once, with no pause. */
  readonly now?: boolean;
}

/**
 * What an act's answer says of it, `answered`, given where its call stands: its receipt, where it
 * names the act; else where the call stands for the next attempt. Throws `Refused`,
 * `Unauthenticated` or `Unsure` where the answer decides the call; and `NotTheShape` for another
 * service's problem of status 4xx or 501 where nothing may have landed, which is `Unsure` where
 * something may have.
 */
function judged(retry: Retry, answered: Answered, standing: Standing): Receipt | Standing {
  const { status, problem, answer } = answered;
  const { maybe, renewed } = standing;
  if (status === 200 && problem === undefined && isReceipt(answer)) {
    if (answer.id === retry.id && answer.digest === retry.digest) {
      return answer;
    }
    return { maybe: true, why: "a receipt of another act", renewed };
  }
  if (status === 401) {
    if (!renewed) {
      return { ...standing, renewed: true, now: true };
    }
    if (maybe) {
      throw new Unsure(retry, "401 after an attempt that may have landed");
    }
    throw new Unauthenticated("the server did not take the call's token, read twice");
  }
  const client = status >= 400 && status < 500;
  if (answered.foreign && (client || status === 501)) {
    // Another service refused the call, and recorded nothing; only an attempt before may have
    // reached munus.
    if (maybe) {
      throw new Unsure(
        retry,
        `a problem of status ${status} that is not munus's, after an attempt that may have landed`,
      );
    }
    throw new NotTheShape(status, answered.text);
  }
  if (problem === undefined) {
    return { maybe: true, why: `an answer of status ${status} that is not a receipt`, renewed };
  }
  if ((status === PLANE || (client && problem.reason === "id_conflict")) && planes(problem)) {
    throw new Refused(problem);
  }
  if ((client || status === 501) && problem.code !== "transient") {
    if (maybe) {
      throw new Unsure(retry, `\`${problem.reason}\` after an attempt that may have landed`);
    }
    throw new Refused(problem);
  }
  return { maybe: true, why: `\`${problem.reason}\``, renewed };
}

/**
 * Where an act's call stands after an attempt that came to no answer, `error`. Throws `Unsure` where
 * the host cannot be reached, where the caller aborted the attempt once it had gone, which may
 * have reached the server, and where an attempt sent nothing (`Unsent`) after one that may have
 * landed, with what stopped it as its `cause`; and, where nothing may have landed, what stopped an
 * attempt that sent nothing, itself: the issuer's error, the token's `RangeError`, the caller's
 * reason.
 */
function unanswered(
  retry: Retry,
  error: unknown,
  standing: Standing,
  signal: AbortSignal | undefined,
): Standing {
  if (error instanceof Missed) {
    if (error.nowhere) {
      throw new Unsure(retry, error.message);
    }
    return { ...standing, maybe: standing.maybe || error.reached, why: error.message, now: false };
  }
  if (error instanceof Unsent) {
    if (!standing.maybe) {
      throw error.cause;
    }
    const why = `${error.message}, after an attempt that may have landed`;
    throw new Unsure(retry, why, { cause: error.cause });
  }
  if (signal?.aborted === true) {
    throw new Unsure(retry, "the caller aborted the call", { cause: error });
  }
  throw error;
}

/**
 * Sends `retry`, byte for byte, until it is sure or the deadline passes, and answers the act's
 * receipt; `landed` says whether it may have landed before the call. Throws `Refused` where the
 * plane refused it, or where an answer refused it before any attempt may have landed;
 * `NotTheShape` where another service's problem of status 4xx or 501 answered it before any attempt
 * may have landed; `Unauthenticated` for a token refused twice so; `Unsure` with the retry
 * otherwise, the caller's reason as its cause where the caller aborted once an attempt had begun;
 * the caller's reason where it aborted before; and, before any attempt may have landed, what the
 * token's callable threw or rejected with, whatever it is, and `RangeError` for a token it cannot
 * send.
 */
export async function sent(
  calling: Calling,
  retry: Retry,
  landed: boolean,
  signal: AbortSignal | undefined,
): Promise<Receipt> {
  signal?.throwIfAborted();
  let standing: Standing = { maybe: landed, why: "", renewed: false };
  let pause = calling.pause;
  const ends = performance.now() + calling.deadline;
  for (;;) {
    let asked = 0;
    try {
      // oxlint-disable-next-line no-await-in-loop -- attempts are made one after another, by design
      const answered = await attempted(calling, "acts", retry.body, 0, signal);
      const after = judged(retry, answered, standing);
      if (!("maybe" in after)) {
        return after;
      }
      [standing, asked] = [after, answered.asked];
    } catch (error) {
      standing = unanswered(retry, error, standing, signal);
    }
    if (standing.now !== true) {
      const waited = Math.max(pause, asked);
      if (performance.now() + waited > ends) {
        throw new Unsure(retry, standing.why);
      }
      try {
        // oxlint-disable-next-line no-await-in-loop -- the pause between two attempts
        await paused(waited, signal);
      } catch (error) {
        if (standing.maybe) {
          throw new Unsure(retry, "the caller aborted the call", { cause: error });
        }
        throw error;
      }
      pause = Math.min(pause * 2, calling.longest);
    }
    standing = { ...standing, now: false };
  }
}

/** Whether `value` is an object as a receipt is, naming an id and a digest. */
function isReceipt(value: unknown): value is Receipt {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof Reflect.get(value, "id") === "string" &&
    typeof Reflect.get(value, "digest") === "string"
  );
}

/**
 * Whether `answered` is a refusal: a problem of status 4xx not `transient`, or of status 501. A
 * refusal, as a 401, says only that its own attempt moved nothing.
 */
function refusal(answered: Answered): boolean {
  const { status, problem } = answered;
  return (
    problem !== undefined && ((status < 500 && problem.code !== "transient") || status === 501)
  );
}

/**
 * What a read's or a signal's answer says, `answered`: what it answered, or why the call is tried
 * again. Throws `Refused`, `NotTheShape` or `Unauthenticated` where the answer decides the call;
 * a first 401 is tried again at once, as `again`, its `renewed`. A 200 is an answer only where its
 * body is a JSON object, as every answer of the wire is; any other body is `NotTheShape`.
 */
function read(
  answered: Answered,
  renewed: boolean,
): { readonly answer: unknown } | { readonly why: string; readonly again?: true } {
  const { status, problem, answer, text } = answered;
  const object = typeof answer === "object" && answer !== null && !Array.isArray(answer);
  if (status === 200 && problem === undefined && object) {
    return { answer };
  }
  if (status === 401) {
    if (!renewed) {
      return { why: "401", again: true };
    }
    throw new Unauthenticated("the server did not take the call's token, read twice");
  }
  if (problem === undefined) {
    if (status < 500) {
      throw new NotTheShape(status, text);
    }
    return { why: `an answer of status ${status} that is not a problem` };
  }
  if (refusal(answered)) {
    throw new Refused(problem);
  }
  return { why: `\`${problem.reason}\`` };
}

/**
 * The whole seconds left of `hold` milliseconds once `elapsed` have passed, and never more than is
 * left: a call the server holds asks for them at each attempt, so that it ends within its own time
 * whenever an attempt dropped, as the Rust client's.
 */
function left(hold: number, elapsed: number): number {
  return Math.max(0, Math.floor((hold - elapsed) / 1000));
}

/**
 * One attempt of a read or a signal, `attempted`'s: what it came to, or why no whole answer came,
 * where the call is tried again. Sets `reached` where the attempt may have reached the plane and
 * no answer came: no whole answer to a request that was sent, or anything else that ended it once
 * `fetch` was called. Throws what stopped an attempt that sent nothing, `Unreachable` for a host
 * that cannot be reached, and anything else that ended the attempt.
 */
async function tried(
  calling: Calling,
  route: string,
  body: string,
  hold: number,
  signal: AbortSignal | undefined,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the call sets
  reached: Reached,
): Promise<Answered | string> {
  const flying: Reached = { reached: false };
  try {
    return await attempted(calling, route, body, hold, signal, flying);
  } catch (error) {
    if (error instanceof Unsent) {
      throw error.cause;
    }
    if (!(error instanceof Missed)) {
      reached.reached ||= flying.reached;
      throw error;
    }
    reached.reached ||= error.reached;
    if (error.nowhere) {
      throw new Unreachable(error.message);
    }
    return error.message;
  }
}

/**
 * Sends `body` on the route `route` names for the whole seconds left of what the server may hold
 * the call, `hold` milliseconds, all of them at the first attempt; again while no answer comes; and
 * answers what came. Throws `Refused` for a problem the server answered; `Unauthenticated` for a
 * token refused twice; `NotTheShape` for an answer of another shape; `Unreachable` at the deadline,
 * or at once where the host cannot be reached; the caller's reason where it aborted; and
 * `RangeError` for a token it cannot send. `reached`, where given, is set once an attempt may have
 * reached the plane: an answer that is no refusal and no 401, no whole answer to an attempt that
 * was sent, or anything that ends an attempt once `fetch` was called; so that, whatever ends the
 * call, its caller can tell whether it may have moved something.
 */
export async function called(
  calling: Calling,
  route: (seconds: number) => string,
  body: string,
  hold: number,
  signal: AbortSignal | undefined,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the call sets
  reached?: Reached,
): Promise<unknown> {
  const cell = reached ?? { reached: false };
  signal?.throwIfAborted();
  let renewed = false;
  let pause = calling.pause;
  const begun = performance.now();
  const ends = begun + calling.deadline + hold;
  let made = 0;
  for (;;) {
    const seconds = left(hold, made === 0 ? 0 : performance.now() - begun);
    made += 1;
    let said: { readonly answer: unknown } | { readonly why: string; readonly again?: true };
    let asked = 0;
    // oxlint-disable-next-line no-await-in-loop -- attempts are made one after another, by design
    const answered = await tried(calling, route(seconds), body, seconds * 1000, signal, cell);
    if (typeof answered === "string") {
      said = { why: answered };
    } else {
      cell.reached ||= answered.status !== 401 && !refusal(answered);
      [said, asked] = [read(answered, renewed), answered.asked];
    }
    if ("answer" in said) {
      return said.answer;
    }
    if (said.again === true) {
      renewed = true;
    } else {
      const waited = Math.max(pause, asked);
      if (performance.now() + waited > ends) {
        throw new Unreachable(said.why);
      }
      // oxlint-disable-next-line no-await-in-loop -- the pause between two attempts
      await paused(waited, signal);
      pause = Math.min(pause * 2, calling.longest);
    }
  }
}
