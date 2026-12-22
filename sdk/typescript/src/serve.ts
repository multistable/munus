// SPDX-License-Identifier: Apache-2.0
/**
 * A test's munus: `serve` starts the program, `munus serve`, in development, on a port the system
 * chooses on this machine, in memory, in a fresh folder and with no variable, as the Python
 * client's suite starts it, and answers when it is ready. Node alone: the package's `./serve`,
 * which its main entry never imports.
 *
 * The program is the one the caller names, else the one `MUNUS_BIN` names, which the repository's
 * stage sets to the program the workspace's tests build. The helper never chooses a port and never
 * runs the launcher of the program's npm package; it stops the program with `SIGTERM` and waits
 * for it, and ends it when the process that started it exits.
 */

import { spawn } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

import { Client } from "./client.ts";
import type { ClientOptions } from "./client.ts";

/** The variable that names the program, as the repository's stage sets it. */
const VARIABLE = "MUNUS_BIN";

/** How a test's munus is started. */
export interface ServeOptions {
  /** The program, `munus`: the one `MUNUS_BIN` names where none is given. */
  readonly program?: string;
  /** Whether its clock is held, moving only when `Served.moved` moves it. */
  readonly held?: boolean;
}

/** A running `munus serve`, in development. */
export interface Served {
  /** The URL of its HTTP API, which a `Client` is made with. */
  readonly api: string;
  /** The URL of its A2A edge. */
  readonly a2a: string;
  /** The token it issued at its start, which it takes for any principal in development. */
  readonly token: string;
  /** A client of it, as `principal` where given, with `options` beside. */
  client(principal?: string, options?: Partial<Omit<ClientOptions, "server" | "token">>): Client;
  /**
   * Moves its held clock to `to`, in the store's seconds, once its courier has passed there, and
   * answers the time it holds; a time it has passed leaves it where it is.
   */
  moved(to: number): Promise<number>;
  /** Stops it, waits for it to end, and removes its folder. */
  stop(): Promise<void>;
  /** `stop`, for `await using`. */
  [Symbol.asyncDispose](): Promise<void>;
}

/**
 * Starts `munus serve` in development, and answers it once it has said it is ready. Rejects with
 * an `Error` that names the two ways to give the program, where neither does; and with one that
 * names the code it ended with, where it ends, or says something else, before it is ready.
 */
export async function serve(options: ServeOptions = {}): Promise<Served> {
  const program = options.program ?? process.env[VARIABLE];
  if (program === undefined || program === "") {
    throw new Error(
      `name the program, munus: give \`serve\` its \`program\`, or set \`${VARIABLE}\``,
    );
  }
  const folder = await mkdtemp(join(tmpdir(), "munus-serve-"));
  const clock = options.held === true ? ["--clock", "held"] : [];
  const child = spawn(program, ["serve", "--port", "0", ...clock], {
    cwd: folder,
    env: {},
    stdio: ["ignore", "pipe", "ignore"],
  });
  const killed = (): void => {
    child.kill("SIGKILL");
  };
  process.once("exit", killed);
  const ended = new Promise<void>((resolve) => {
    child.once("close", () => {
      resolve();
    });
  });
  const stop = async (): Promise<void> => {
    process.removeListener("exit", killed);
    if (child.exitCode === null && child.signalCode === null) {
      child.kill("SIGTERM");
    }
    await ended;
    await rm(folder, { recursive: true, force: true });
  };
  let ready: Ready;
  try {
    ready = await readied(child.stdout, ended);
    // What it says after, which no one reads, never fills the pipe it writes to.
    child.stdout.resume();
  } catch (error) {
    await stop();
    throw error;
  }
  return {
    ...ready,
    client: (principal, settings = {}) =>
      new Client({
        ...settings,
        server: ready.api,
        token: () => ready.token,
        ...(principal === undefined ? {} : { principal }),
      }),
    moved: (to) => moved(ready, to),
    stop,
    [Symbol.asyncDispose]: stop,
  };
}

/** What the program says once it is ready. */
interface Ready {
  readonly api: string;
  readonly a2a: string;
  readonly token: string;
}

/**
 * What the first line of `output` says, which must be the event `server.ready`. Rejects where the
 * program ends first, or says something else, naming nothing of what it said, which holds a token.
 */
async function readied(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a stream is read, which changes it
  output: NodeJS.ReadableStream,
  ended: Promise<void>,
): Promise<Ready> {
  const lines = createInterface({ input: output });
  const next = lines[Symbol.asyncIterator]().next();
  const first = await Promise.race([
    next.then((line) => (line.done === true ? null : line.value)),
    ended.then(() => null),
  ]);
  lines.close();
  let said: unknown;
  try {
    said = first === null ? null : JSON.parse(first);
  } catch {
    said = null;
  }
  if (typeof said === "object" && said !== null && Reflect.get(said, "event") === "server.ready") {
    const api: unknown = Reflect.get(said, "api");
    const a2a: unknown = Reflect.get(said, "a2a");
    const token: unknown = Reflect.get(said, "token");
    if (typeof api === "string" && typeof a2a === "string" && typeof token === "string") {
      return { api, a2a, token };
    }
  }
  throw new Error(
    first === null
      ? "the program ended before it said it was ready"
      : "the program's first line was not `server.ready` with its `api`, `a2a` and `token`",
  );
}

/** Moves the held clock of the server `ready` to `to`, and answers the time it holds. */
async function moved(ready: Ready, to: number): Promise<number> {
  const answer = await fetch(`${ready.api}/v1/clock`, {
    method: "POST",
    headers: { authorization: `Bearer ${ready.token}`, "content-type": "application/json" },
    body: JSON.stringify({ to: String(to) }),
    signal: AbortSignal.timeout(10_000),
  });
  const said: unknown = await answer.json();
  const now: unknown =
    typeof said === "object" && said !== null ? Reflect.get(said, "now") : undefined;
  if (!answer.ok || (typeof now !== "string" && typeof now !== "number")) {
    throw new Error(`the server did not move its clock: status ${answer.status}`);
  }
  return Number(now);
}
