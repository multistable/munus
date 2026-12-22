// SPDX-License-Identifier: Apache-2.0
/**
 * A test's use of `@munus/client/serve`, which runs on Node alone: compiled with Node's types, as
 * a test that starts munus is, under the strictest configuration.
 */

import type { Client } from "@munus/client";
import { serve } from "@munus/client/serve";
import type { ServeOptions, Served } from "@munus/client/serve";

/** A server whose clock is held, ana's client of it, and the time its clock reads a minute on. */
export async function heldAMinute(program: string): Promise<[Client, number]> {
  const options: ServeOptions = { program, held: true };
  await using served: Served = await serve(options);
  const ana: Client = served.client("ana", { deadline: 1000 });
  return [ana, await served.moved((await served.moved(0)) + 60)];
}
