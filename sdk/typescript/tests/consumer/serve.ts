// SPDX-License-Identifier: Apache-2.0
/**
 * A test's use of `@munus/client/serve`, which runs on Node alone: compiled with Node's types, as
 * a test that starts munus is, under the strictest configuration.
 */

import type { Client, Json } from "@munus/client";
import { serve } from "@munus/client/serve";
import type { ServeOptions, Served } from "@munus/client/serve";

/** The roles and the limits of a test, as its options take them. */
const SETTINGS: Pick<ServeOptions, "roles" | "limits"> = {
  roles: [{ name: "agent", match: "exact", lease: "none", scope: "key", eligible: ["ana"] }],
  limits: { burst: "1/1m" },
};

/** The names of the events of a server's log a minute on, once it has stopped. */
export async function events(): Promise<(Json | undefined)[]> {
  const served: Served = await serve({ held: true, ...SETTINGS });
  await served.moved((await served.now()) + 60);
  await served.stop();
  return served.log.map((line) => line["event"]);
}

/** A server whose clock is held, ana's client of it, and the time its clock reads a minute on. */
export async function heldAMinute(program: string): Promise<[Client, number]> {
  const options: ServeOptions = { program, held: true };
  await using served: Served = await serve(options);
  const ana: Client = served.client("ana", { deadline: 1000 });
  return [ana, await served.moved((await served.moved(0)) + 60)];
}
