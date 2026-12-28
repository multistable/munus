// SPDX-License-Identifier: Apache-2.0
/**
 * The suite's munus: each test file starts `munus serve` once through the package's own helper,
 * `serve`, with the program `MUNUS_BIN` names, which the stage sets to the program the workspace's
 * tests build, and stops it when the file ends; the owner has declared `agent`, whose seats are
 * keys, open to any principal, and `review`, whose seats match by prefix and whose holds have no
 * lease, as the Python client's suite declares them.
 */

import { after, before } from "node:test";

import type { Client } from "../src/client.ts";
import type { Unnamed } from "../src/client.ts";
import { serve } from "../src/serve.ts";
import type { Served } from "../src/serve.ts";
import "./stamped.ts";

/** The owner's rules: `agent`, whose seats are keys, and `review`, matched by prefix, no lease. */
const RULES: readonly Unnamed[] = [
  { act: "rule", as: "owner", declared: ["agent", ["eligible", "any"], ["scope", "key"]] },
  {
    act: "rule",
    as: "owner",
    declared: [
      "review",
      ["eligible", "any"],
      ["lease", "none"],
      ["match", "prefix"],
      ["scope", "key"],
    ],
  },
];

/** A server, its clock held where `held` says, where the owner has declared `agent` and `review`. */
export async function started(held = false): Promise<Served> {
  const running = await serve({ held });
  try {
    const owner = running.client("owner");
    for (const rule of RULES) {
      // oxlint-disable-next-line no-await-in-loop -- the rules are declared one after the other
      await owner.act(rule);
    }
  } catch (error) {
    await running.stop();
    throw error;
  }
  return running;
}

/**
 * The file's server, started before its first test and stopped after its last, its clock held
 * where `held` says: a getter, since it is started once the file's tests begin.
 */
export function served(held = false): () => Served {
  let running: Served | undefined;
  before(async () => {
    running = await started(held);
  });
  after(async () => {
    await running?.stop();
  });
  return () => {
    if (running === undefined) {
      throw new Error("the file's server is started before its first test");
    }
    return running;
  };
}

/** A name of its own, from `name`: the name and eight hexadecimal digits. */
export function named(name: string): string {
  return `${name}-${crypto.randomUUID().slice(0, 8)}`;
}

/** A principal of its own, named from `name`, registered at its own seat `agent/<name>`. */
export async function registered(server: Served, name: string): Promise<[Client, string]> {
  const who = named(name);
  const client = server.client(who);
  await client.register(`agent/${who}`);
  return [client, `agent/${who}`];
}

/** How many tasks wait unattended at the agent's seat `seat`, as its holder reads it. */
export async function unattended(server: Served, seat: string): Promise<string> {
  const holder = server.client(seat.replace(/^agent\//u, ""));
  const seen = await holder.read(seat, { seat });
  return seen.seat?.unattended ?? "";
}
