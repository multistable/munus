// SPDX-License-Identifier: Apache-2.0
/**
 * A listener on the loopback that is not munus: it answers every call as a test says, and counts
 * the calls it took, so that a test sees what the client does with an answer munus never gives.
 */

import { createServer } from "node:http";

/** What the listener answers each call: its status, its type and its body. */
export interface Answer {
  readonly status: number;
  readonly type: string;
  readonly body: string;
}

/** A listener answering as `answer` says, the URL it serves at, and how many calls it took. */
export interface Listening {
  readonly url: string;
  readonly calls: () => number;
  readonly close: () => Promise<void>;
}

/**
 * Starts a listener on `127.0.0.1` that answers each call `answer`; or, given several, each call the
 * next of them, the last for every call after.
 */
export async function listening(answers: Answer | readonly Answer[]): Promise<Listening> {
  const each: readonly Answer[] = "status" in answers ? [answers] : answers;
  let taken = 0;
  const server = createServer((request, response) => {
    const answer = each[Math.min(taken, each.length - 1)] ?? { status: 500, type: "", body: "" };
    taken += 1;
    request.resume();
    request.once("end", () => {
      response.writeHead(answer.status, { "content-type": answer.type });
      response.end(answer.body);
    });
  });
  await new Promise<void>((resolve) => {
    server.listen(0, "127.0.0.1", resolve);
  });
  const address = server.address();
  const port = typeof address === "object" && address !== null ? address.port : 0;
  return {
    url: `http://127.0.0.1:${port}`,
    calls: () => taken,
    close: async () => {
      server.closeAllConnections();
      await new Promise<void>((resolve) => {
        server.close(() => {
          resolve();
        });
      });
    },
  };
}
