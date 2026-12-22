// SPDX-License-Identifier: Apache-2.0
/**
 * A door on 127.0.0.1 that a runtime's server would be: it answers each bell or call munus rings
 * it with by its handler, and keeps each, its headers and its bytes, and each status it answered;
 * and what the tests of a door share: a runtime whose door it is, and what a sender would send.
 */

import { createHash } from "node:crypto";
import { once } from "node:events";
import { createServer } from "node:http";

import type { Client } from "../src/client.ts";
import type { Served } from "../src/serve.ts";

/** Headers by their names, as Node's server gives them, each a text or texts. */
export type Named = Readonly<Record<string, string | readonly string[] | undefined>>;

/** What came to the door: its headers and its body, as Node's server gives them. */
export interface Rang {
  readonly headers: Named;
  readonly body: Readonly<Uint8Array>;
}

/** What a doorway answers what came with: a status and a body. */
export type Handler = (rang: Rang) => Promise<readonly [number, string]>;

/** A door on 127.0.0.1 at `url`, answering what came by its handler. */
export interface Doorway {
  readonly url: string;
  /** What came, in the order rung. */
  readonly rung: readonly Rang[];
  /** Each status answered, in the same order. */
  readonly answered: readonly number[];
  /** The first `count` that came, once they have: the runner's own timeout ends a test that waits on more. */
  bells(count: number): Promise<readonly Rang[]>;
  /** Stops answering. */
  close(): Promise<void>;
}

/** Opens a doorway answering by `handler`; a handler that throws is answered 500. */
export async function doorway(handler: Handler): Promise<Doorway> {
  const rung: Rang[] = [];
  const answered: number[] = [];
  const waiting = new Set<() => void>();
  const server = createServer((request, response) => {
    const chunks: Uint8Array[] = [];
    request.on("data", (chunk: unknown) => {
      if (chunk instanceof Uint8Array) {
        chunks.push(chunk);
      }
    });
    request.once("end", () => {
      const rang = { headers: request.headers, body: Buffer.concat(chunks) };
      const answer = ([status, body]: readonly [number, string]): void => {
        response.writeHead(status, { "content-type": "application/json" });
        response.end(body);
        rung.push(rang);
        answered.push(status);
        for (const woken of waiting) {
          woken();
        }
      };
      handler(rang).then(answer, () => {
        answer([500, "{}"]);
      });
    });
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  const port = typeof address === "object" && address !== null ? address.port : 0;
  return {
    url: `http://127.0.0.1:${port}/bell`,
    rung,
    answered,
    bells: async (count) => {
      const { promise, resolve } = Promise.withResolvers<readonly Rang[]>();
      const woken = (): void => {
        if (rung.length >= count) {
          resolve(rung.slice(0, count));
        }
      };
      waiting.add(woken);
      woken();
      try {
        const came = await promise;
        return came;
      } finally {
        waiting.delete(woken);
      }
    },
    close: async () => {
      server.closeAllConnections();
      server.close();
      await once(server, "close");
    },
  };
}

/** A development door's check: a server on a laptop rings with no token. */
export function laptop(token: string | undefined): boolean {
  return token === undefined;
}

/**
 * A runtime's registration of a region of `review` of its own, its door at `door`, and its card
 * saying that what runs there may be woken where `wakeable`: the runtime's client and the region.
 */
export async function opened(
  server: Served,
  door: Doorway,
  wakeable = false,
): Promise<[Client, string]> {
  const name = crypto.randomUUID().slice(0, 8);
  const runtime = server.client(`runtime-${name}`);
  const region = `review/r-${name}`;
  const hold = (await runtime.register(region)).opened[0]?.fact ?? "";
  if (wakeable) {
    await runtime.card(hold, { wakeable: true });
  }
  await runtime.door(hold, door.url);
  return [runtime, region];
}

/**
 * Returns once `as`'s `task` reads `taken`: munus records a door's `taken` once the door has
 * answered, so a pull made as the answer goes can come before it. Each time it reads otherwise,
 * it waits for the task to change past what it read, a wait the server holds; under a held clock
 * that wait ends at a change alone, so nothing here counts on time.
 */
export async function taken(client: Client, as: string, task: string): Promise<void> {
  let seen = (await client.readTask(as, task)).task;
  while (seen?.position !== "taken") {
    const read = { joined: seen?.joined_messages?.length ?? 0, position: seen?.position ?? "" };
    // oxlint-disable-next-line no-await-in-loop -- each wait starts from the read before it
    const waited = await client.waitChanged(as, task, { ...read, seconds: 60 });
    if (waited.waited !== "changed") {
      throw new Error(`the task did not move from ${read.position}: ${task}`);
    }
    // oxlint-disable-next-line no-await-in-loop -- each read follows the change it waited for
    seen = (await client.readTask(as, task)).task;
  }
}

/** The text of `body`, read as UTF-8. */
export function text(body: Readonly<Uint8Array>): string {
  return new TextDecoder().decode(body);
}

/** The bytes of `body`, written as UTF-8. */
export function bytes(body: string): Uint8Array {
  return new TextEncoder().encode(body);
}

/** `headers` with the digest of `body`, and `body`: what a sender the door lets in would send. */
export function digested(headers: Named, body: Readonly<Uint8Array>): Rang {
  const digest = createHash("sha256").update(body).digest("base64");
  return { headers: { ...headers, "content-digest": `sha-256=:${digest}:` }, body };
}

/** The fields of `rang`'s body, as JSON reads them; none where it is no object. */
export function fields(rang: Rang): Record<string, unknown> {
  const value: unknown = JSON.parse(text(rang.body));
  const read: Record<string, unknown> = {};
  if (typeof value === "object" && value !== null) {
    for (const key of Object.keys(value)) {
      const field: unknown = Reflect.get(value, key);
      read[key] = field;
    }
  }
  return read;
}
