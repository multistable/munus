// SPDX-License-Identifier: Apache-2.0
/**
 * A consumer's use of the package, compiled by the package's check against the packed package
 * under each configuration here: every public name, and the wire's open sums, whose declarations
 * the compiler checks too.
 */

import {
  canonical,
  Client,
  digestOf,
  digestOfPlan,
  EXIT_CLASSES,
  LONGEST_TOKEN,
  MunusError,
  NotTheShape,
  notTheShape,
  REASONS,
  Refused,
  refused,
  Retry,
  Unauthenticated,
  unauthenticated,
  Unreachable,
  unreachable,
  Unsure,
  unsure,
} from "@munus/client";
import type {
  ActOptions,
  CallOptions,
  Carding,
  ClientOptions,
  Code,
  Json,
  Kept,
  Kind,
  Reason,
  Registered,
  Ruling,
  Sending,
  Unnamed,
  Wire,
} from "@munus/client";

/** A task's id, read from a thing a read names, as a consumer narrows the wire's keyed sum. */
export function taskOf(thing: Wire.read.Thing): string | undefined {
  return thing.task;
}

/** What the digest of a send, and a plan's, answer, or the fix of the refusal of a number. */
export async function digests(act: Wire.act.Act, plan: Json): Promise<string[]> {
  try {
    return [await digestOf(act), await digestOfPlan(plan), canonical({ act: "send" })];
  } catch (error) {
    if (refused(error, "malformed") && error instanceof Refused) {
      return [error.fix];
    }
    throw error;
  }
}

/** The exit class of a reason's code, as the command line gives it. */
export function exitOf(reason: Reason): number | undefined {
  const registered: Registered | undefined = REASONS[reason];
  const code: Code | undefined = registered?.code;
  return code === undefined ? undefined : EXIT_CLASSES[code];
}

/** What a wait saw first of a task, by the wire's open sum of what is seen. */
export function seenFirst(waited: Wire.waited.Waited): Wire.seen.Seen | undefined {
  return "seen" in waited ? waited.seen[0] : undefined;
}

/** A client of munus on this machine, its token read at each attempt, no longer than the bound. */
export function clientOf(token: () => Promise<string>): Client {
  const options: ClientOptions = {
    server: "http://127.0.0.1:7117",
    token: async () => (await token()).slice(0, LONGEST_TOKEN),
    principal: "ana",
    deadline: 30_000,
  };
  return new Client(options);
}

/** Ana's send to bo about a task, named, abortable, and the owner's rule of a role. */
export async function sendAndRule(
  ana: Client,
  owner: Client,
  signal: AbortSignal,
): Promise<[Wire.receipt.Receipt, Wire.receipt.Receipt]> {
  const sending: Sending & ActOptions = { about: "task-1", joins: true, id: "c-1", signal };
  const ruling: Ruling & CallOptions = { eligible: ["ana"], scope: "key", signal };
  return [
    await ana.send("agent/ana", "agent/bo", "ten", sending),
    await owner.rule("desk", ruling),
  ];
}

/** A runtime's card, and an act it makes in full, its id the client's to give. */
export async function cardAndAct(
  runtime: Client,
  hold: string,
  act: Unnamed,
): Promise<[Wire.signalled.CardKept, Wire.receipt.Receipt]> {
  const carding: Carding = { wakeable: true, skills: [{ id: "sums", summary: "Adds." }] };
  return [await runtime.card(hold, carding), await runtime.act(act)];
}

/** What a program does with each kind of failure, by `kind`, and by each kind's own predicate. */
export function handled(error: unknown): string {
  if (!(error instanceof MunusError)) {
    return "not munus's";
  }
  const kind: Kind = error.kind;
  switch (kind) {
    case "refused":
      return refused(error) ? error.reason : "";
    case "unsure":
      return unsure(error) ? JSON.stringify(error.retry) : "";
    case "unauthenticated":
      return unauthenticated(error) ? error.fix : "";
    case "not_the_shape":
      return notTheShape(error) ? String(error.status) : "";
    case "unreachable":
      return unreachable(error) ? error.why : "";
  }
}

/** An unsure act's retry kept as text, read back, and each failure the client makes. */
export function failures(text: string): [Kept, MunusError[]] {
  const kept: Kept = Retry.fromJSON(text);
  return [
    kept,
    [
      new Unsure(Retry.fromJSON(text), "no whole answer"),
      new Unauthenticated("read twice"),
      new NotTheShape(404, ""),
      new Unreachable("no connection"),
    ],
  ];
}
