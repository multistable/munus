// SPDX-License-Identifier: Apache-2.0
/**
 * What the tests of a turn share: tasks sent to bo, the calls a proxy passed, bo's client through
 * a proxy, and an issuer whose reads a test sets.
 */

import { Client } from "../src/client.ts";
import type { Served } from "../src/serve.ts";
import { Proxy } from "./proxy.ts";
import { registered } from "./served.ts";

/** More answers than a test's calls, for a proxy to lose every one. */
export const EVERY = 1_000_000;

/** What a test reads of the tasks sent: ana's client, her seat, bo's seat and the tasks. */
export interface Sent {
  readonly ana: Client;
  readonly from: string;
  readonly at: string;
  readonly tasks: readonly string[];
}

/**
 * Ana sends bo a task at his seat for each of `texts`, in order, `first` and `second` unless told,
 * and bo takes the first `taken` of them.
 */
export async function sent(
  server: Served,
  taken = 2,
  texts: readonly string[] = ["first", "second"],
): Promise<Sent> {
  const [ana, from] = await registered(server, "ana");
  const [bo, at] = await registered(server, "bo");
  const tasks: string[] = [];
  for (const text of texts) {
    // oxlint-disable-next-line no-await-in-loop -- the tasks are sent in order
    const receipt = await ana.send(from, at, text);
    tasks.push(receipt.opened[0]?.fact ?? "");
  }
  for (const task of tasks.slice(0, taken)) {
    // oxlint-disable-next-line no-await-in-loop -- the tasks are taken in order
    await bo.take(at, task);
  }
  return { ana, from, at, tasks };
}

/** One call a proxy passed: what it is, and what it names. */
export type Named = readonly [string, readonly string[]];

/**
 * Each body a proxy passed, as the call it is and what it names: a pull and its tasks, a cursor
 * and its task, a read and what it reads, or an act and its declared task or turn.
 */
export function calls(bodies: readonly string[]): Named[] {
  return bodies.map((body): Named => {
    const shape: unknown = JSON.parse(body);
    const pull = field(shape, "pull");
    if (pull !== undefined) {
      return ["pull", textsIn(field(pull, "tasks"))];
    }
    const cursor = field(shape, "cursor");
    if (cursor !== undefined) {
      return ["cursor", textsIn([field(cursor, "task")])];
    }
    const of = field(shape, "of");
    if (typeof of === "object" && of !== null) {
      return ["read", textsIn(Object.values(of))];
    }
    const declared = field(shape, "declared");
    const named = Array.isArray(declared)
      ? declared.map((item: unknown): unknown => {
          if (!Array.isArray(item)) {
            return item;
          }
          const pair: readonly unknown[] = item;
          return pair[1];
        })
      : [];
    return [textsIn([field(shape, "act")])[0] ?? "", textsIn(named)];
  });
}

/** The field `name` of `value`, where it is an object that has one. */
function field(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null ? Reflect.get(value, name) : undefined;
}

/** Each of `value`'s items as text, where it is a list. */
function textsIn(value: unknown): string[] {
  return Array.isArray(value) ? value.map(String) : [];
}

/** The principal of the agent's seat `seat`, `agent/<principal>`. */
export function principalOf(seat: string): string {
  return seat.slice("agent/".length);
}

/**
 * A client of the holder of `seat` through `proxy`, its deadline short, its token the server's own
 * or what `issuer` gives.
 */
export function beside(
  server: Served,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the proxy the client calls through
  proxy: Proxy,
  seat: string,
  issuer?: () => string | Promise<string>,
): Client {
  return new Client({
    server: proxy.url,
    token: issuer ?? (() => server.token),
    principal: principalOf(seat),
    deadline: 300,
    pause: 10,
    longest: 50,
  });
}

/** A proxy before the server that loses the first `lose` answers, and bo's client through it. */
export async function through(server: Served, seat: string, lose = 0): Promise<[Proxy, Client]> {
  const proxy = await Proxy.start(server.api, lose);
  return [proxy, beside(server, proxy, seat)];
}

/**
 * An issuer that, at each read numbered in `reads` from 1, does what that holds: throws an error,
 * gives a text in place of the server's token, or runs a step and then gives the server's token.
 * At any other read it gives the server's own token.
 */
export function minting(
  server: Served,
  reads: ReadonlyMap<number, Error | string | (() => unknown)>,
): () => Promise<string> {
  let read = 0;
  return async () => {
    read += 1;
    const given = reads.get(read);
    if (given instanceof Error) {
      throw given;
    }
    if (typeof given === "string") {
      return given;
    }
    await given?.();
    return server.token;
  };
}
