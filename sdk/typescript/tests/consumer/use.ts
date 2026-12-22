// SPDX-License-Identifier: Apache-2.0
/**
 * A consumer's use of the package, compiled by the package's check against the packed package
 * under each configuration here: every public name, and the wire's open sums, whose declarations
 * the compiler checks too.
 */

import {
  called,
  canonical,
  Client,
  digestOf,
  digestOfPlan,
  Door,
  DoorRefused,
  doorRefused,
  EXIT_CLASSES,
  LONGEST_TOKEN,
  MunusError,
  NotTheShape,
  notTheShape,
  REASONS,
  REPLY_TYPE,
  reply,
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
  Came,
  Carding,
  ChangeOptions,
  Check,
  ClientOptions,
  Code,
  DoorHeaders,
  DoorOptions,
  Failure,
  Json,
  Kept,
  Kind,
  Reason,
  Registered,
  Ruling,
  Sending,
  Unnamed,
  UntilOptions,
  WaitedWithAnswer,
  WaitOptions,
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

/** A sender's wait until its task is asked or ends, a runtime's wait on its seat, and a holder's for a change. */
export async function waits(
  ana: Client,
  bo: Client,
  signal: AbortSignal,
): Promise<[Json | undefined, WaitedWithAnswer, Wire.waited.Waited]> {
  const until: UntilOptions = { seconds: 10, until: "asked", signal };
  const onSeat: WaitOptions = { seconds: 0 };
  const changed: ChangeOptions = { joined: 1, position: "input_required", seconds: 10 };
  const asked = await ana.waitTask("agent/ana", "task-1", until);
  return [
    asked.answer?.text,
    await bo.waitSeat("agent/bo", onSeat),
    await bo.waitChanged("agent/bo", "task-1", changed),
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

/** The six kinds of failure, in the order a program's `switch` names them. */
export const KINDS: readonly Kind[] = [
  "refused",
  "unsure",
  "unauthenticated",
  "not_the_shape",
  "unreachable",
  "untrusted",
];

/** What a program does with each kind of failure, by its `kind`, each arm reading its own fields. */
export function handled(failure: Failure): string {
  switch (failure.kind) {
    case "refused":
      return failure.reason;
    case "unsure":
      return failure.retry.id;
    case "unauthenticated":
      return failure.fix;
    case "not_the_shape":
      return String(failure.status);
    case "unreachable":
      return failure.why;
    case "untrusted":
      return failure.fix;
    default:
      // A kind a later release adds, which this program does not know.
      return "a kind this program does not know";
  }
}

/** A failure a call rejected with, as `MunusError` knows it, or `undefined` where it is none. */
export function failureOf(error: unknown): Failure | undefined {
  if (!(error instanceof MunusError)) {
    return undefined;
  }
  if (refused(error) || unsure(error) || unauthenticated(error)) {
    return error;
  }
  return notTheShape(error) || unreachable(error) ? error : undefined;
}

/** An act left unsure, sent again as its `fix` says. */
export async function settled(client: Client, error: Unsure): Promise<Wire.receipt.Receipt> {
  return client.again(error.retry);
}

/** An unsure act's retry kept as text, read back, and each failure the client makes. */
export async function failures(text: string): Promise<[Kept, Failure[]]> {
  const kept: Kept = await Retry.fromJSON(text);
  return [
    kept,
    [
      new Unsure(await Retry.fromJSON(text), "no whole answer"),
      new Unauthenticated("read twice"),
      new NotTheShape(404, ""),
      new Unreachable("no connection"),
    ],
  ];
}

/**
 * What a door that serves bells and calls at one URL answers what came: its status, its type and
 * its body, by the case that came, a `switch` with no default that names both; or by the check
 * that refused it.
 */
export async function answered(
  options: DoorOptions,
  headers: DoorHeaders,
  body: Uint8Array,
): Promise<[number, string, string]> {
  try {
    const came: Came = await new Door(options).came(headers, body);
    switch (came.kind) {
      case "bell":
        return [200, REPLY_TYPE, reply(came.bell.address === "" ? "gone" : "taken")];
      case "call":
        return [200, REPLY_TYPE, came.call.wake === "" ? "" : called()];
    }
  } catch (error) {
    if (doorRefused(error) && error instanceof DoorRefused) {
      const check: Check = error.check;
      return [error.status, REPLY_TYPE, `${error.what} ${check}`];
    }
    throw error;
  }
}
