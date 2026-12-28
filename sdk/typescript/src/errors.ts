// SPDX-License-Identifier: Apache-2.0
/**
 * What a call to munus fails with, six kinds under one base, `MunusError`, whose `kind` names
 * each, so that a `switch` over it is whole: the plane's refusal, as the wire's problem says it
 * (`Refused`); an act left unsure, which hands back its retry (`Unsure`); a call the server did not
 * let in (`Unauthenticated`); an answer that is not the call's shape (`NotTheShape`); a read or a
 * signal that came to no answer (`Unreachable`); and a server whose certificate the runtime does
 * not trust, to which nothing was sent (`Untrusted`). Each says what happened, `why`, and what to
 * do next, `fix`, as fields; none holds the token or the server's URL in its text. Each is known
 * by its predicate, `refused`, `unsure`, `unauthenticated`, `notTheShape`, `unreachable` or
 * `untrusted`, from any copy of the package, which `instanceof` would not know.
 *
 * A turn's end that hands back tasks its caller was never shown, as `Turn.run` tells it, is a
 * `MunusError` of a kind of its own, `UnseenTasks`, known by `unseenTasks`; so is what a door's
 * checks refuse of a bell or a wake's call, `DoorRefused`, known by `doorRefused`. No call failed,
 * so neither is one of the six.
 */

import type { Json } from "./json.ts";
import { NAME, REASONS } from "./reasons.ts";
import type { Code } from "./reasons.ts";
import type { Retry } from "./retry.ts";
import type { Turn } from "./turn.ts";
import type { OpenAnswers, OpenReason, Problem, Reason } from "./wire/problem.ts";
import type { Receipt } from "./wire/receipt.ts";
import type { Shown } from "./wire/signalled.ts";

/** The mark of an error of this package, by which another copy of it knows one. */
const MARK = Symbol.for("munus.error");

/**
 * The kind of an error of this package, each the kind of one class: the six a call fails with, a
 * `Failure`; the kind a turn's end tells of tasks its caller was never shown; and a door's refusal.
 */
export type Kind =
  | "refused"
  | "unsure"
  | "unauthenticated"
  | "not_the_shape"
  | "unreachable"
  | "untrusted"
  | "unseen_tasks"
  | "door_refused";

/**
 * What a call fails with: one of the six errors, whose `kind` a `switch` reads, each arm reading
 * its own fields. A release may add a kind, so a `switch` keeps a `default` branch for a kind it
 * does not know, and a kind added is not a break.
 */
export type Failure = Refused | Unsure | Unauthenticated | NotTheShape | Unreachable | Untrusted;

/**
 * An error of this package: a call to munus that came to no answer of the shape it asked for, one
 * of the six kinds of a `Failure`; a turn's end that handed back tasks, `UnseenTasks`; or what a
 * door's checks refused, `DoorRefused`.
 */
export abstract class MunusError extends Error {
  /**
   * Which kind it is: a `Failure`'s is one of six today, and a release may add one, so a `switch`
   * over it keeps a `default` branch.
   */
  abstract readonly kind: Kind;
  /** What happened, in words that hold no token and no server's URL. */
  readonly why: string;
  /** What to do next. */
  abstract readonly fix: string;

  constructor(why: string, message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = new.target.name;
    this.why = why;
    Object.defineProperty(this, MARK, { value: true });
  }
}

/**
 * The plane refused the call: the problem it answered, field by field. `reason` names the refusal
 * and `code` its class, which a program branches on; `details` holds its facts by name; `fix` says
 * what to do; `answers` says who can clear it, `caller`, `owner` or `operator`: the member the
 * problem carries as a member's name (`NAME`), one a later version adds kept as its text, and
 * where it carries none or anything else, its reason's own, or `undefined` for a reason the
 * registry does not know; `rule` names the guard that refused, where one did. A refusal the client
 * gives before anything is sent has no status, where Python's has 0; nor has the `plan_ended` that
 * `Client.apply` makes from a recorded receipt, after the plane answered. `receipt` is the act's
 * own where the plane recorded it though it refuses what the act asked, as an apply whose plan's
 * pass failed (`Client.apply`).
 */
export class Refused extends MunusError {
  readonly kind = "refused";
  readonly problem: Problem | Omit<Problem, "status">;
  readonly status: number | undefined;
  readonly code: Code;
  readonly reason: OpenReason;
  readonly details: { readonly [key: string]: Json };
  readonly fix: string;
  readonly answers: OpenAnswers | undefined;
  readonly rule: string | undefined;
  readonly page: string;
  readonly receipt: Receipt | undefined;

  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's problem and receipt as JSON gives them, whose open names the rule reads as mutable
  constructor(problem: Problem | Omit<Problem, "status">, receipt?: Receipt) {
    super(problem.title, `${problem.reason}: ${problem.title} ${problem.fix}`);
    this.problem = problem;
    this.status = "status" in problem ? problem.status : undefined;
    this.code = problem.code;
    this.reason = problem.reason;
    this.details = problem.details;
    this.fix = problem.fix;
    const own = Object.hasOwn(REASONS, problem.reason)
      ? REASONS[problem.reason]?.answers
      : undefined;
    const carried: unknown = problem.answers;
    this.answers = typeof carried === "string" && NAME.test(carried) ? carried : own;
    this.rule = problem.rule;
    this.page = problem.type;
    this.receipt = receipt;
  }
}

/**
 * An act whose call ended with no answer that says whether it was recorded: it may have landed,
 * or the server may never have been reached. Its `retry` sends it again, byte for byte, under its
 * id, through `Client.again`, which settles it either way. `cause` is the caller's reason where
 * the caller aborted the call.
 */
export class Unsure extends MunusError {
  readonly kind = "unsure";
  readonly retry: Retry;
  readonly fix: string =
    "Send the act again with `client.again(error.retry)`, as often as it takes: it lands once.";

  constructor(retry: Retry, why: string, options?: ErrorOptions) {
    super(why, `the act \`${retry.id}\` may or may not have landed: ${why}`, options);
    this.retry = retry;
  }
}

/** The server did not let the call in: its token was refused, read twice, with nothing more said. */
export class Unauthenticated extends MunusError {
  readonly kind = "unauthenticated";
  readonly fix: string =
    "Give the client a token this server trusts, its own or its issuer's: it did not take the one the client read twice.";

  constructor(why: string) {
    super(why, why);
  }
}

/** The server's answer was not the call's shape: its status, and its body as it came. */
export class NotTheShape extends MunusError {
  readonly kind = "not_the_shape";
  readonly status: number;
  readonly body: string;
  readonly fix: string =
    "Give the client the URL of munus's API, the `api` its `serve` prints: this answer is none of its shapes.";

  constructor(status: number, body: string) {
    const why = `an answer of status ${status} that is not the call's shape`;
    super(why, why);
    this.status = status;
    this.body = body;
  }
}

/**
 * `list`, a list the client reads itself of `answer`, a 200's JSON object, as a wait's `seen` or a
 * pull's `shown`, where it is one: its type says what the wire gives, not what came. Throws
 * `NotTheShape`, of status 200 and `answer` as its body, where it is missing or no list.
 */
export function listOf<T>(list: readonly T[], answer: unknown): readonly T[] {
  const came: unknown = list;
  if (!Array.isArray(came)) {
    throw new NotTheShape(200, JSON.stringify(answer));
  }
  return list;
}

/**
 * A read or a signal that came to no whole answer by the client's deadline, or at once from a host
 * that cannot be reached. A read changes nothing; a signal may have landed, and made again it
 * states the same, a door or a card in place of any stated since. `cause` is the caller's reason
 * where the caller aborted the call.
 */
export class Unreachable extends MunusError {
  readonly kind = "unreachable";
  readonly fix: string =
    "See that munus is serving at the client's server, then make the same call again: a read changes nothing, and a signal states the same again, a door or a card in place of any stated since.";

  constructor(why: string, options?: ErrorOptions) {
    super(why, why, options);
  }
}

/**
 * A server whose certificate the runtime does not trust for its host: issued by an authority it
 * does not trust, for another host, or out of its dates, as Node names each. The handshake ended
 * before the request was written, so nothing was sent, and the call is not made again; an act is
 * left unsure only where an attempt before it may have landed. `why` names Node's code. Trust is
 * the runtime's: Node's own list of authorities and `NODE_EXTRA_CA_CERTS`.
 */
export class Untrusted extends MunusError {
  readonly kind = "untrusted";
  readonly fix: string =
    "If your organisation issues the server's certificate, name its authority in `NODE_EXTRA_CA_CERTS` for the process; else tell whoever runs the server. Never write the server `http://`: the token would cross the network in clear.";

  constructor(why: string) {
    super(why, why);
  }
}

/**
 * A turn's end found tasks it holds that its caller was never shown: no cursor and no `attend` were
 * made, and the turn is open. `tasks` are those tasks, now shown, each with its message.
 */
export class UnseenTasks extends MunusError {
  readonly kind = "unseen_tasks";
  readonly turn: Turn;
  readonly tasks: readonly Shown[];
  readonly fix: string =
    "Handle each of `tasks`, now shown, then end the `turn` again: it attends nothing unseen.";

  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the turn, which stays open
  constructor(turn: Turn, tasks: readonly Shown[]) {
    const names = tasks.map((shown) => shown.task).join(", ");
    const why = `the turn \`${turn.name}\` holds tasks its caller was never shown: ${names}`;
    super(why, why);
    this.turn = turn;
    this.tasks = tasks;
  }
}

/** Which of a door's checks refused what came: its token, its digest, its shape, or its time. */
export type Check = "unsigned" | "altered" | "malformed" | "stale";

/** The status a door answers each check's refusal with. */
const STATUS: { readonly [check in Check]: 400 | 401 | 409 } = {
  unsigned: 401,
  altered: 400,
  malformed: 400,
  stale: 409,
};

/**
 * What a door's checks refused (`Door`): a bell munus rang or a wake's call it made, `what`, and
 * the check that refused it, `check`; the Python client's eight refusals as two fields, its
 * `BellUnsigned` being `what` `bell` and `check` `unsigned`. The door answers it with `status`,
 * which munus reads as no answer, and does nothing it asks.
 */
export class DoorRefused extends MunusError {
  readonly kind = "door_refused";
  readonly what: "bell" | "call";
  readonly check: Check;
  /** 401 for a token the door does not let in, 409 for a time that has passed, else 400. */
  readonly status: 400 | 401 | 409;
  readonly fix: string =
    "Answer with `status` and do nothing it asks: munus reads it as no answer, and rings or calls again on its schedule.";

  constructor(what: "bell" | "call", check: Check, why: string) {
    super(why, why);
    this.what = what;
    this.check = check;
    this.status = STATUS[check];
  }
}

/** Whether `error` is an error of this package, of any copy of it, of the kind `kind`. */
function marked(error: unknown, kind: Kind): error is MunusError {
  return (
    typeof error === "object" &&
    error !== null &&
    MARK in error &&
    Reflect.get(error, "kind") === kind
  );
}

/**
 * Whether `error` is the plane's refusal, of `reason` where one is named: a `Refused` of this copy
 * of the package or of another, which `instanceof` would not know.
 */
export function refused(error: unknown, reason?: Reason): error is Refused {
  if (typeof error !== "object" || error === null || !(MARK in error) || !("problem" in error)) {
    return false;
  }
  return reason === undefined || Reflect.get(error, "reason") === reason;
}

/** Whether `error` is an act left unsure, `Unsure`, of any copy of the package. */
export function unsure(error: unknown): error is Unsure {
  return marked(error, "unsure");
}

/** Whether `error` is a call the server did not let in, `Unauthenticated`, of any copy. */
export function unauthenticated(error: unknown): error is Unauthenticated {
  return marked(error, "unauthenticated");
}

/** Whether `error` is an answer not of the call's shape, `NotTheShape`, of any copy. */
export function notTheShape(error: unknown): error is NotTheShape {
  return marked(error, "not_the_shape");
}

/** Whether `error` is a read or a signal that came to no answer, `Unreachable`, of any copy. */
export function unreachable(error: unknown): error is Unreachable {
  return marked(error, "unreachable");
}

/** Whether `error` is a server whose certificate was not trusted, `Untrusted`, of any copy. */
export function untrusted(error: unknown): error is Untrusted {
  return marked(error, "untrusted");
}

/** Whether `error` is a turn's end that handed back tasks, `UnseenTasks`, of any copy. */
export function unseenTasks(error: unknown): error is UnseenTasks {
  return marked(error, "unseen_tasks");
}

/** Whether `error` is what a door's checks refused, `DoorRefused`, of any copy of the package. */
export function doorRefused(error: unknown): error is DoorRefused {
  return marked(error, "door_refused");
}
