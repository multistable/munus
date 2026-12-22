// SPDX-License-Identifier: Apache-2.0
import { timingSafeEqual } from "node:crypto";

import { Door, REPLY_TYPE, called, doorRefused, reply } from "@munus/client";

/** A door that lets in `token` alone: each bell answered `taken`, each wake's call `ok`. */
export function answering(
  token: string,
  now = (): number => Date.now() / 1000,
): (request: Request) => Promise<Response> {
  const expected = Buffer.from(token);
  const verified = (given: string | undefined): boolean =>
    given !== undefined &&
    Buffer.byteLength(given) === expected.length &&
    timingSafeEqual(Buffer.from(given), expected);
  const door = new Door({ verified, now }); // `now` in seconds, as munus counts them
  const headers = { "content-type": REPLY_TYPE };
  return async (request: Request): Promise<Response> => {
    try {
      const came = await door.came(request.headers, new Uint8Array(await request.arrayBuffer()));
      return new Response(came.kind === "bell" ? reply("taken") : called(), { headers });
    } catch (error) {
      if (!doorRefused(error)) throw error;
      return new Response("{}", { status: error.status, headers });
    }
  };
}
