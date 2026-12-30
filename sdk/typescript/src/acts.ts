// SPDX-License-Identifier: Apache-2.0
/**
 * The shapes of the acts and the signals `Client` sends, as the wire spells them, and the checks
 * made before anything is sent: arguments that say what no one act does raise `RangeError`, as the
 * Python client's raise `ValueError`.
 */

import { problem } from "./digest.ts";
import { Refused } from "./errors.ts";
import type { Json } from "./json.ts";
import type { MadeAs, Under } from "./wire/act.ts";
import type { Card, Door, Skill } from "./wire/signal.ts";
import type { Receipt } from "./wire/receipt.ts";

/** What a send says beside its content, each where given (§4.1 to §4.3, §8.4, §10). */
export interface Sending {
  /** A task the send is about: it joins the task while it is open, else opens a new one. */
  readonly about?: string;
  /** An instant of the ledger's time, in seconds, by which a reply is due: a question. */
  readonly replyBy?: number;
  /** Whether the send may only join `about`, refused `closed` once the task has ended. */
  readonly joins?: boolean;
  /** The first message of a conversation, in which the send opens a new task. */
  readonly thread?: string;
  /** The conversation a send about nothing starts, in its sender's words. */
  readonly context?: string;
  /** An instant of the ledger's time, in seconds, by which the task it opens ends. */
  readonly deadline?: number;
  /** The turn, its name or `none`. */
  readonly turn?: string;
  /**
   * The task the send is for, one that `turn` fetched: needed where that turn fetched several and
   * the send opens a new task, which is then made under it (§10).
   */
  readonly parent?: string;
  /** Whether the send asks for a wake at its seat (§8.4, rule 7). */
  readonly wake?: boolean;
  /**
   * Whether the send is a plan, recorded and sending nothing until its author applies it
   * (`Client.applyRead`, `Client.apply`) (§5).
   */
  readonly plan?: boolean;
  /** An instant of the ledger's time, in seconds, by which a plan expires unapplied: a plan's alone. */
  readonly expires?: number;
}

/** What a rule of a role states, each where given (§3.1, §3.2). */
export interface Ruling {
  /** Who may take its seats: `any`, or the principals that alone may, one at least. */
  readonly eligible?: "any" | readonly string[];
  /** Its lease: `none`. */
  readonly lease?: string;
  /** How a take's seat covers its seats: `exact` or `prefix`. */
  readonly match?: string;
  /** Its scope: `key`. */
  readonly scope?: string;
}

/** What a card states of its runtime (§8.4, §12), each where given. */
export interface Carding {
  readonly wait?: number;
  readonly repeatSafe?: boolean;
  readonly sharedState?: boolean;
  readonly wakeable?: boolean;
  readonly arrivalsWake?: boolean;
  readonly name?: string;
  readonly summary?: string;
  readonly version?: string;
  readonly skills?: readonly Skill[];
  readonly accepts?: readonly string[];
  readonly gives?: readonly string[];
}

/** What an act or a read is made as: `owner`, for the scope's owner, or an agent's seat. */
export function madeAs(seat: string): MadeAs {
  return seat === "owner" ? "owner" : { seat };
}

/**
 * What a send to `to`, a seat or a list of seats, states, from `sending`, the list first in its
 * order. Throws `RangeError` where two of its words say what no one send does: `about` with
 * `thread`, `context` with either, `replyBy` or `joins` without `about`, `joins` with a deadline
 * or a parent, or `expires` without `plan`; and `Refused` where the list names no seat,
 * `empty_selection`, or a seat twice, `selection_repeats`, its `address` the seat whose second
 * mention comes first, as the plane refuses each.
 */
export function sendDeclared(to: string | readonly string[], sending: Sending): Json[] {
  const { about, replyBy, joins = false, thread, context, deadline, turn } = sending;
  const { parent, plan = false, expires } = sending;
  if (about !== undefined && thread !== undefined) {
    throw new RangeError("a send is about a task, or in the thread of a message, one of the two");
  }
  if (context !== undefined && (about !== undefined || thread !== undefined)) {
    throw new RangeError("a send about a task or in a thread names no conversation of its own");
  }
  if (about === undefined && (replyBy !== undefined || joins)) {
    throw new RangeError(
      "a send that waits for a reply, or may only join, says what task it is about",
    );
  }
  if (joins && deadline !== undefined) {
    throw new RangeError("a send that may only join opens no task for a deadline to end");
  }
  if (joins && parent !== undefined) {
    throw new RangeError("a send that may only join opens no task to be made under a parent");
  }
  if (expires !== undefined && !plan) {
    throw new RangeError("a send expires unapplied only as a plan");
  }
  if (typeof to !== "string" && to.length === 0) {
    throw new Refused(problem("empty_selection", {}));
  }
  const twice = typeof to === "string" ? undefined : namedTwice(to);
  if (twice !== undefined) {
    throw new Refused(problem("selection_repeats", { address: twice }));
  }
  const stated: [string, Json | undefined][] = [
    ["about", about === undefined ? undefined : ["task", about]],
    ["about", thread === undefined ? undefined : ["message", thread]],
    ["context", context],
    ["deadline", deadline === undefined ? undefined : String(deadline)],
    ["expires", expires === undefined ? undefined : String(expires)],
    ["joins", joins ? true : undefined],
    ["parent", parent === undefined ? undefined : ["task", parent]],
    ["plan", plan ? true : undefined],
    ["reply_by", replyBy === undefined ? undefined : String(replyBy)],
    ["turn", turn],
  ];
  const named: Json = typeof to === "string" ? to : [...to];
  return [
    named,
    ...stated.flatMap(([word, value]) => (value === undefined ? [] : [[word, value]])),
  ];
}

/**
 * The seat of `seats` named a second time first, in the list's order, which `selection_repeats`
 * names as its `address`; `undefined` where each is named once.
 */
function namedTwice(seats: readonly string[]): string | undefined {
  const seen = new Set<string>();
  for (const seat of seats) {
    if (seen.has(seat)) {
      return seat;
    }
    seen.add(seat);
  }
  return undefined;
}

/**
 * What a rule of `role` states, from `ruling`. Throws `RangeError` where `eligible` is a text other
 * than `any`, which the wire would read as no form, or a list that names nobody.
 */
export function ruleDeclared(role: string, ruling: Ruling): Json[] {
  const { eligible, lease, match, scope } = ruling;
  if (typeof eligible === "string" && eligible !== "any") {
    throw new RangeError(
      `\`eligible\` is \`any\` or a list of principals, not a text: a principal is named as [${JSON.stringify(eligible)}]`,
    );
  }
  if (typeof eligible === "object" && eligible.length === 0) {
    throw new RangeError("`eligible` names one principal at least, or is `any`");
  }
  const named: Json | undefined = typeof eligible === "object" ? [...eligible] : eligible;
  const stated: [string, Json | undefined][] = [
    ["eligible", named],
    ["lease", lease],
    ["match", match],
    ["scope", scope],
  ];
  return [role, ...stated.flatMap(([word, value]) => (value === undefined ? [] : [[word, value]]))];
}

/** The door of `registration` at `url`, with its wait and its hands at once where given. */
export function doorOf(registration: string, url: string, wait?: number, atOnce?: number): Door {
  return {
    registration,
    url,
    ...(wait === undefined ? {} : { wait: String(wait) }),
    ...(atOnce === undefined ? {} : { at_once: String(atOnce) }),
  };
}

/**
 * The card of `registration`, from `carding`, as the wire spells it. Throws `RangeError` where
 * `skills`, `accepts` or `gives` is a text, which a caller untyped may give for a list.
 */
export function cardOf(registration: string, carding: Carding): Card {
  const { wait, repeatSafe, sharedState, wakeable, arrivalsWake, name, summary, version } = carding;
  const lists = { skills: carding.skills, accepts: carding.accepts, gives: carding.gives };
  for (const [field, values] of Object.entries(lists)) {
    if (typeof values === "string") {
      throw new RangeError(`\`${field}\` is a list, and never a text: ${JSON.stringify(values)}`);
    }
  }
  const said = {
    repeat_safe: repeatSafe,
    shared_state: sharedState,
    wakeable,
    arrivals_wake: arrivalsWake,
    name,
    summary,
    version,
  };
  return {
    registration,
    ...(wait === undefined ? {} : { wait: String(wait) }),
    ...Object.fromEntries(Object.entries(said).filter(([, value]) => value !== undefined)),
    ...(lists.skills === undefined || lists.skills.length === 0
      ? {}
      : { skills: [...lists.skills] }),
    ...(lists.accepts === undefined || lists.accepts.length === 0
      ? {}
      : { accepts: [...lists.accepts] }),
    ...(lists.gives === undefined || lists.gives.length === 0 ? {} : { gives: [...lists.gives] }),
  };
}

/**
 * The hold that `receipt` says the act `word`, made as `as` stating `declared`, began, where the
 * act takes the seat it is made as: what the client's acts as that seat are made under from now on.
 */
export function begun(
  word: string,
  as: MadeAs,
  declared: readonly Json[],
  receipt: Receipt,
): readonly [string, Under] | undefined {
  const seat = typeof as === "object" ? as.seat : undefined;
  const opened = receipt.opened[0];
  if (word !== "take" || seat === undefined || !declared.includes(seat) || opened === undefined) {
    return undefined;
  }
  const at = receipt.incarnation === undefined ? {} : { incarnation: receipt.incarnation };
  return [seat, { hold: opened.fact, ...at }];
}

/**
 * The hold an act `word` made as `as`, stating `declared`, is made under: that of the nearest seat
 * at or above `as` this client registered, where the act is no take of that seat, which presents
 * its incarnation itself.
 */
export function underOf(
  under: ReadonlyMap<string, Under>,
  word: string,
  as: string,
  declared: readonly Json[],
): Under | undefined {
  const above = [...under.keys()].filter((seat) => `${as}/`.startsWith(`${seat}/`));
  if (above.length === 0 || (word === "take" && declared.includes(as))) {
    return undefined;
  }
  const nearest = above.reduce((one, other) => (other.length > one.length ? other : one));
  return under.get(nearest);
}
