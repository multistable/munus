// SPDX-License-Identifier: Apache-2.0
/**
 * A test's munus: `serve` starts the program, `munus serve`, in development, on a port the system
 * chooses on this machine, in memory, in a fresh folder, with the roles and the limits it is given
 * and no other variable, and answers when it is ready. Node alone: the package's `./serve`, which its main entry never imports.
 *
 * The program is the one the caller names, else the one `MUNUS_BIN` names, which the repository's
 * stage sets to the program the workspace's tests build. The helper never chooses a port and never
 * runs the launcher of the program's npm package.
 *
 * Two things end the program: `stop()`, which sends it `SIGTERM`, waits for it and removes its
 * folder; and a normal exit of the process that started it, which kills it and removes its folder
 * as that process exits. Once the program is ready the helper keeps its process open no longer, so
 * a process that never calls `stop()` still ends. A process killed by a signal runs no code as it
 * ends, and leaves the program running: a test calls `stop()` in its `after`.
 */

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { rmSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { Socket } from "node:net";
import { constants as system, tmpdir } from "node:os";
import { join } from "node:path";
import type { Readable } from "node:stream";

import { Client } from "./client.ts";
import type { ClientOptions } from "./client.ts";
import { clock } from "./clock.ts";
import { isValue } from "./digest.ts";
import type { Value } from "./digest.ts";
import type { Json } from "./json.ts";
import { Printed, object, unset, within } from "./printed.ts";

/** The variable that names the program, as the repository's stage sets it. */
const VARIABLE = "MUNUS_BIN";

/** What a caller does where the program cannot be used. */
const NAME_IT = `give \`serve\` the path of munus as its \`program\`, or set \`${VARIABLE}\` to it`;

/** The settings `serve` gives the server, each by its option, and the variable that holds it as JSON. */
const SETTINGS = { roles: "MUNUS_CHARTER_ROLES", limits: "MUNUS_CHARTER_LIMITS" } as const;

/** What a refusal of a setting says of where it came from. */
const GIVEN: string = `\`serve\` gives \`roles\` as \`${SETTINGS.roles}\` and \`limits\` as \`${SETTINGS.limits}\``;

/** How a test's munus is started. */
export interface ServeOptions {
  /** The program, `munus`: the one `MUNUS_BIN` names where none is given. */
  readonly program?: string;
  /** Whether its clock is held, moving only when `Served.moved` moves it. */
  readonly held?: boolean;
  /**
   * The server's setting `charter.roles`, in the form `munus describe setting charter.roles` gives:
   * a list of roles, each naming its five fields.
   */
  readonly roles?: readonly { readonly [field: string]: Value }[];
  /** The server's setting `charter.limits`: a value for each limit's name, as `burst`. */
  readonly limits?: { readonly [name: string]: string };
}

/** A running `munus serve`, in development. */
export interface Served {
  /** The URL of its HTTP API, which a `Client` is made with. */
  readonly api: string;
  /** The URL of its A2A edge. */
  readonly a2a: string;
  /** The token it issued at its start, which it takes for any principal in development. */
  readonly token: string;
  /**
   * The lines of its log read so far, in their order, each parsed anew: the first is `server.ready`,
   * without its `token`. An act may be answered before its line has come; once `stop` has answered,
   * each line that the server wrote is there. What is no whole line of a JSON object, as a launcher
   * may print, is left out.
   */
  readonly log: readonly { readonly [key: string]: Json }[];
  /** A client of it, as `principal` where given, with `options` beside. */
  client(principal?: string, options?: Partial<Omit<ClientOptions, "server" | "token">>): Client;
  /**
   * Moves its held clock to `to`, in whole seconds since 1970, once its courier has passed there,
   * and answers the time it holds; a time it has passed leaves it where it is. Rejects with
   * `Refused` for a `to` that the server does not take; with `Unreachable` where a server that runs
   * gives no whole answer; and with an `Error` where the server does not hold its clock, was
   * stopped, or has ended, saying how.
   */
  moved(to: number): Promise<number>;
  /** The time its held clock holds, in whole seconds since 1970. Rejects as `moved` does. */
  now(): Promise<number>;
  /** Stops it, waits for it to end, and removes its folder. */
  stop(): Promise<void>;
  /** `stop`, for `await using`. */
  [Symbol.asyncDispose](): Promise<void>;
}

/**
 * Starts `munus serve` in development, and answers it once it has said it is ready. Rejects with
 * an `Error` that names the two ways to give the program, where neither does; and, where the
 * program cannot be started, ends before it is ready or says something else first, with one that
 * names the program, the system's code or the code it ended with, and those two ways, and nothing
 * of what it printed, having removed its folder. Where a role or a limit is not as the server takes
 * it, it rejects with `Refused`, of the reason `settings_refused`, whose `details` hold the `change`
 * to make; and one that JSON has no form for is a `TypeError`, before anything is started.
 */
export async function serve(options: ServeOptions = {}): Promise<Served> {
  const settings = given(options);
  const program = options.program ?? process.env[VARIABLE];
  if (program === undefined || program === "") {
    throw new Error(
      `name the program, munus: give \`serve\` its \`program\`, or set \`${VARIABLE}\``,
    );
  }
  const folder = await mkdtemp(join(tmpdir(), "munus-serve-"));
  const held = options.held === true;
  const child = spawn(program, ["serve", "--port", "0", ...(held ? ["--clock", "held"] : [])], {
    cwd: folder,
    env: settings,
    stdio: ["ignore", "pipe", "ignore"],
  });
  const killed = (): void => {
    child.kill("SIGKILL");
    rmSync(folder, { recursive: true, force: true });
  };
  process.once("exit", killed);
  let unstarted: string | undefined;
  const ended = new Promise<void>((resolve) => {
    child.once("close", () => {
      resolve();
    });
    // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the error Node gives a program it could not start
    child.once("error", (error: NodeJS.ErrnoException) => {
      unstarted = error.code ?? error.message;
      resolve();
    });
  });
  const printed = printedBy(child.stdout);
  let stopped = false;
  const stop = async (): Promise<void> => {
    process.removeListener("exit", killed);
    keeps(child, true);
    if (child.exitCode === null && child.signalCode === null) {
      child.kill("SIGTERM");
    }
    await ended;
    stopped = true;
    await rm(folder, { recursive: true, force: true });
  };
  await printed.spoke;
  const { api, a2a, token } = object(printed.line);
  const named = printed.lines.length > 0;
  if (!named || typeof api !== "string" || typeof a2a !== "string" || typeof token !== "string") {
    const spoke = printed.line !== "";
    await (spoke ? stop() : ended.then(stop));
    const how = spoke
      ? "did not say `server.ready`, with its `api`, `a2a` and `token`, on its first line"
      : `${endingOf(child)} before it said it was ready`;
    const said = unstarted === undefined ? how : `could not be started: ${unstarted}`;
    throw unset(printed.line, GIVEN) ?? new Error(`the program \`${program}\` ${said}: ${NAME_IT}`);
  }
  // The process that started it is not kept open by it.
  keeps(child, false);
  const how = async (longest: number): Promise<string | undefined> =>
    (await within(ended, longest)) ? `\`${program}\` ${endingOf(child)}` : undefined;
  const clocked = { api, token, held, stopped: () => stopped, ended: how };
  return {
    api,
    a2a,
    token,
    get log() {
      return printed.log;
    },
    client: (principal, more = {}) =>
      new Client({
        ...more,
        server: api,
        token: () => token,
        ...(principal === undefined ? {} : { principal }),
      }),
    moved: (to) => clock(clocked, to),
    now: () => clock(clocked, 0),
    stop,
    [Symbol.asyncDispose]: stop,
  };
}

/** Whether `child` and its output keep the process that started it open, as `keep` says. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a child process, held or let go
function keeps(child: ChildProcess, keep: boolean): void {
  const output = child.stdout;
  if (keep) {
    child.ref();
    if (output instanceof Socket) {
      output.ref();
    }
  } else {
    child.unref();
    if (output instanceof Socket) {
      output.unref();
    }
  }
}

/** What a program prints on `output`, taken as it comes. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a stream is read, which changes it
function printedBy(output: Readable): Printed {
  const printed = new Printed();
  output.setEncoding("utf8").on("data", (text: string) => {
    printed.came(text);
  });
  output.once("close", () => {
    printed.ended();
  });
  return printed;
}

/** How `child`, which has ended, ended. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a child process, whose end is read
function endingOf(child: ChildProcess): string {
  return child.signalCode === null
    ? `ended with code ${child.exitCode}`
    : `was ended by signal ${system.signals[child.signalCode]}`;
}

/** The variables that give the server what `options` holds of its settings, each as JSON. */
function given(options: ServeOptions): Record<string, string> {
  const settings: Record<string, string> = {};
  for (const name of ["roles", "limits"] as const) {
    const value = options[name];
    if (value !== undefined) {
      settings[SETTINGS[name]] = written(name, value);
    }
  }
  return settings;
}

/** `value` as JSON. Throws `TypeError` where it holds what JSON has no form for, `name` naming it. */
function written(name: string, value: unknown): string {
  const finite = (_: string, held: unknown): unknown => {
    if (typeof held === "number" && !Number.isFinite(held)) {
      throw unformed(name);
    }
    return held;
  };
  if (!isValue(value)) {
    throw unformed(name);
  }
  return JSON.stringify(value, finite);
}

/** The error for the option `name`, which holds what JSON has no form for. */
function unformed(name: string): TypeError {
  return new TypeError(
    `\`${name}\` holds what JSON has no form for, and \`serve\` gives it to the server as JSON`,
  );
}
