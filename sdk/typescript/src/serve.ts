// SPDX-License-Identifier: Apache-2.0
/**
 * A test's munus: `serve` starts the program, `munus serve`, in development, in memory, on a port
 * the system chooses on this machine, with the roles and the limits it is given, and answers once
 * it is ready; a test then gets a client for each of its agents, moves the clock where it is held,
 * reads the log, and stops the server. Node alone: the package's `./serve`, which its main entry
 * never imports.
 *
 * The program is the one the caller names, else the one `MUNUS_BIN` names, else `munus` on the
 * path, and only one of the client's own version is started: the version that the release stamps in
 * the package's `package.json`, spelled as the program spells its own. It runs in an empty folder
 * made for it, and is given one variable of the shell's, `PATH`, so that no `MUNUS_` variable there
 * changes how it serves.
 *
 * Two things end it: `stop()`, which waits for it; and a normal exit of the process that started
 * it, which kills it as that process exits. Each also removes its folder. A process that a signal
 * kills runs no code as it ends, nor does a worker thread that is terminated: each leaves the
 * server running and its folder there. Once the server is ready the helper keeps its process open
 * no longer, so a process that never calls `stop()` still ends.
 *
 * The program leads a process group of its own, in a session of its own, which a stop signals
 * whole, so that a launcher that runs munus in that group, as npm's does, ends with the munus it
 * runs. A process that leaves the group is not signalled: where it still holds the program's output,
 * the stop rejects. Node reaps a program as it ends, so the group is looked for at that moment, and
 * again as the output closes, and one found empty is signalled no more, since the system may give
 * its number to another. It runs on Linux and macOS, which munus is built for.
 */

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import {
  accessSync,
  closeSync,
  constants,
  fstatSync,
  mkdtempSync,
  openSync,
  readSync,
  rmSync,
  statSync,
  unlinkSync,
} from "node:fs";
import { rm } from "node:fs/promises";
import { createRequire } from "node:module";
import { Socket } from "node:net";
import { constants as system, tmpdir } from "node:os";
import { delimiter, join, resolve } from "node:path";

import { Client } from "./client.ts";
import type { ClientOptions } from "./client.ts";
import { clock, moved } from "./clock.ts";
import { isValue } from "./digest.ts";
import type { Value } from "./digest.ts";
import type { Json } from "./json.ts";
import { LONGEST, Printed, WAITS, lastLines, object, quoted, unset, within } from "./printed.ts";

/** The variable that names the program. */
const VARIABLE = "MUNUS_BIN";

/** The package, whose `package.json` states the client's version. */
const PACKAGE = "@munus/client";

/** The version of the package's `package.json` that no release has stamped. */
const UNSTAMPED = "0.0.0";

/** The settings `serve` gives the server, each by its option, and the variable that holds it as JSON. */
const SETTINGS = { roles: "MUNUS_CHARTER_ROLES", limits: "MUNUS_CHARTER_LIMITS" } as const;

/** What a refusal of a setting says of where it came from. */
const GIVEN: string = `\`serve\` gives \`roles\` as \`${SETTINGS.roles}\` and \`limits\` as \`${SETTINGS.limits}\``;

/** How a test's munus is started. */
export interface ServeOptions {
  /** The path of munus: the one `MUNUS_BIN` names where none is given, else `munus` on the path. */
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
   * Moves its held clock forward to `to`, in whole seconds since 1970, and answers the time it
   * holds, once its courier has passed there. Rejects with `RangeError` where `to` is before the
   * time it holds, which it leaves as it is; with `Refused` for any other `to` that the server does
   * not take; with `Unreachable` where a server that runs gives no whole answer; and with an `Error`
   * where the server does not hold its clock, was stopped, or has ended, saying how.
   */
  moved(to: number): Promise<number>;
  /**
   * The time its held clock holds, in whole seconds since 1970. Rejects as `moved` does, but for its
   * `RangeError`.
   */
  now(): Promise<number>;
  /**
   * Stops it, waits for it to end, and removes its folder; stopped already, it does nothing. Its
   * process group is asked to end, and what is left of it is killed: once the program has ended and
   * nothing holds its output, or after 15 seconds. Rejects, having done the rest, where a process
   * that left the group still holds the output; and where the system does not end the program, which
   * a later stop then tries again.
   */
  stop(): Promise<void>;
  /** `stop`, for `await using`. */
  [Symbol.asyncDispose](): Promise<void>;
}

/**
 * Starts `munus serve` in development, and answers it once it has said it is ready.
 *
 * Rejects with an `Error` where no program is found, where it is not a munus of the client's own
 * version, or where it is not ready, having stopped its process group and removed its folder; it
 * says what of the two it could not do. Where a role or a limit is not as the server takes it, it
 * rejects with `Refused`, of the reason `settings_refused`, whose `details` hold the `change` to
 * make; one that JSON has no form for is a `TypeError`, before anything is started; and settings
 * larger than the system hands to a program are the system's own error, with no server started.
 */
export async function serve(options: ServeOptions = {}): Promise<Served> {
  const settings = given(options);
  const { path, named } = await checked(options.program);
  const folder = mkdtempSync(join(tmpdir(), "munus-serve-"));
  const notes = scratch();
  const held = options.held === true;
  const args = ["serve", "--port", "0", ...(held ? ["--clock", "held"] : [])];
  let program: Program | undefined;
  const removed = atExit(() => {
    program?.signalled("SIGKILL");
    rmSync(folder, { recursive: true, force: true });
  });
  const printed = new Printed();
  let stopped = false;
  const stopping = async (): Promise<void> => {
    const silent = program === undefined || (await ended(program, printed));
    stopped = true;
    try {
      await rm(folder, { recursive: true, force: true });
    } finally {
      removed();
    }
    if (!silent) {
      throw new Error(
        `\`${path}\` was stopped, and ${WAITS.dies / 1000} seconds later a process still holds its output: \`serve\` ends the process group that the program leads, and no process that left it`,
      );
    }
  };
  let under: Promise<void> | undefined;
  const stop = async (): Promise<void> => {
    if (!stopped) {
      under ??= stopping().finally(() => {
        under = undefined;
      });
      await under;
    }
  };
  let ready: Ready;
  try {
    try {
      program = new Program(path, args, { cwd: folder, settings, output: "pipe", notes });
      program.printing(printed);
      await program.started;
    } catch (error) {
      await stop();
      throw error;
    }
    ready = await readied(program, printed, `\`${path}\` (${named})`, { notes, stop });
  } finally {
    closeSync(notes);
  }
  program.loosed();
  const clocked = { ...ready, held, stopped: () => stopped, ended: endedOf(program, printed) };
  return {
    ...ready,
    get log() {
      return printed.log;
    },
    client: (principal, more = {}) =>
      new Client({
        ...more,
        server: ready.api,
        token: () => ready.token,
        ...(principal === undefined ? {} : { principal }),
      }),
    moved: (to) => moved(clocked, to),
    now: () => clock(clocked, 0),
    stop,
    [Symbol.asyncDispose]: stop,
  };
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

/**
 * The program's path, whole, and what named it, once it has said that it is a munus of the client's
 * own version. Throws an `Error` for a client with no version; for a program that is not found; and
 * for one that says no version, or another.
 */
async function checked(program: string | undefined): Promise<{ path: string; named: string }> {
  if (process.platform === "win32") {
    throw new Error("munus has no build for Windows: `serve` runs on Linux and macOS");
  }
  const own = version();
  if (own === undefined) {
    throw new Error(
      `this \`${PACKAGE}\` is not installed from a release, so it has no version to match a munus to: \`serve\` needs one that is`,
    );
  }
  const { path, named } = found(program);
  const { said, how } = await versionOf(path);
  const only = `\`serve\` starts only the munus of the client's own version, ${own}`;
  if (said === undefined) {
    throw new Error(
      `\`${path}\` (${named}) did not say a version of munus: run with \`--version\`, it ${how}; ${only}`,
    );
  }
  if (said !== own) {
    const other = said.trim().split("\n")[0]?.slice(0, 200);
    throw new Error(
      `\`${path}\` (${named}) is munus ${other} and this client is ${PACKAGE} ${own}: ${only}`,
    );
  }
  return { path, named };
}

/**
 * The client's version, as the release stamped it, or `undefined` for a client that no release
 * stamped. The page is asked for by the package's name, which its `exports` give, and not by its
 * place beside this file, where a test bundled into one file would find its own.
 */
function version(): string | undefined {
  try {
    const page: unknown = createRequire(import.meta.url)(`${PACKAGE}/package.json`);
    const stated: unknown =
      typeof page === "object" && page !== null ? Reflect.get(page, "version") : undefined;
    return typeof stated === "string" && stated !== UNSTAMPED ? stated : undefined;
  } catch {
    return undefined;
  }
}

/**
 * The path of munus, whole, and what named it: `program`, else `MUNUS_BIN`, else the path. Throws an
 * `Error` where no file is there.
 */
function found(program: string | undefined): { path: string; named: string } {
  const variable = process.env[VARIABLE];
  const [by, name] = program === undefined ? [VARIABLE, variable] : ["program", program];
  if (name !== undefined && (name !== "" || by !== VARIABLE)) {
    const path = resolve(name);
    if (!isFile(path)) {
      throw new Error(
        `\`${by}\` names \`${path}\`, and \`serve\` finds no file there: it is the path of the munus to start`,
      );
    }
    return { path, named: `from \`${by}\`` };
  }
  const path = (process.env["PATH"] ?? "")
    .split(delimiter)
    .map((folder) => resolve(folder, "munus"))
    .find((file) => isFile(file) && isRunnable(file));
  if (path === undefined) {
    throw new Error(
      `no \`munus\` on the path: install munus, or name the program with \`${VARIABLE}\` or \`program\``,
    );
  }
  return { path, named: "from the path" };
}

/** Whether a file is at `path`. */
function isFile(path: string): boolean {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
}

/** Whether this process may run the file at `path`. */
function isRunnable(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

/**
 * The version that the program at `path` says it is, `undefined` where it says none, and how it
 * ended and what it printed. Its process group is ended too.
 */
async function versionOf(path: string): Promise<{ said?: string; how: string }> {
  const [output, notes] = [scratch(), scratch()];
  try {
    let program: Program;
    try {
      program = new Program(path, ["--version"], { output, notes });
    } catch (error) {
      return { how: `could not be started: ${codeOf(error)}` };
    }
    const removed = atExit(() => {
      program.signalled("SIGKILL");
    });
    try {
      await program.started;
    } catch (error) {
      removed();
      return { how: `could not be started: ${codeOf(error)}` };
    }
    const alone = await program.over(WAITS.says);
    await program.killed();
    removed();
    if (!alone) {
      return { how: `had not ended after ${WAITS.says / 1000} seconds` };
    }
    const out = textOf(output);
    const line = quoted(out.trim() === "" ? textOf(notes) : out);
    const result = object(out)["result"];
    const said: unknown =
      typeof result === "object" && result !== null ? Reflect.get(result, "version") : undefined;
    const how = `${program.ending()}, having printed ${line === "" ? "nothing" : line}`;
    return typeof said === "string" && program.succeeded() ? { said, how } : { how };
  } finally {
    closeSync(output);
    closeSync(notes);
  }
}

/** The system's name of what `error` says, as `EACCES`, or its words where it gives none. */
function codeOf(error: unknown): string {
  if (!(error instanceof Error)) {
    return String(error);
  }
  return "code" in error ? String(error.code) : error.message;
}

/** What is left to do as the process exits, for each program begun and not yet ended. */
const LEFT = new Set<() => void>();

/** Does all that is left, whatever one of them throws, and then throws the first of it. */
function leaves(): void {
  const thrown: unknown[] = [];
  for (const undo of LEFT) {
    try {
      undo();
    } catch (error) {
      thrown.push(error);
    }
  }
  if (thrown.length > 0) {
    throw thrown[0];
  }
}

/**
 * Has `undo` done as the process exits, by its end, by `process.exit` or by an error that nothing
 * catches; what it answers takes that back. One listener does for every program, since Node warns of
 * more than ten.
 */
function atExit(undo: () => void): () => void {
  if (LEFT.size === 0) {
    process.on("exit", leaves);
  }
  LEFT.add(undo);
  return () => {
    LEFT.delete(undo);
    if (LEFT.size === 0) {
      process.removeListener("exit", leaves);
    }
  };
}

/** A file with no name, removed as it is made, that a program writes to: its descriptor. */
function scratch(): number {
  const path = join(tmpdir(), `munus-serve-${crypto.randomUUID()}`);
  const file = openSync(path, "wx+", 0o600);
  unlinkSync(path);
  return file;
}

/** What is written in `file`, its last `LONGEST` bytes where it holds more. */
function textOf(file: number): string {
  const { size } = fstatSync(file);
  const bytes = Buffer.alloc(Math.min(size, LONGEST));
  const read = readSync(file, bytes, 0, bytes.length, size - bytes.length);
  return bytes.toString("utf8", 0, read);
}

/** Where a program runs and what it is given. */
interface Begun {
  /** The folder it runs in, or this process's own. */
  readonly cwd?: string;
  /** The variables it is given beside `PATH`. */
  readonly settings?: Readonly<Record<string, string>>;
  /** Its standard output: a pipe, or a file. */
  readonly output: "pipe" | number;
  /** The file its standard error is written to. */
  readonly notes: number;
}

/** A program that the helper began, the leader of a process group of its own. */
class Program {
  readonly path: string;
  /** Settles once the system has started it; rejects with the system's error where it has not. */
  readonly started: Promise<void>;
  readonly #child: ChildProcess;
  readonly #ended: Promise<void>;
  /** Whether a process of its group may be left. */
  #grouped = true;

  constructor(path: string, args: readonly string[], { cwd, settings, output, notes }: Begun) {
    const shell = process.env["PATH"];
    this.path = path;
    this.#child = spawn(path, args, {
      ...(cwd === undefined ? {} : { cwd }),
      env: { ...(shell === undefined ? {} : { PATH: shell }), ...settings },
      stdio: ["ignore", output, notes],
      detached: true,
    });
    const started = Promise.withResolvers<void>();
    const over = Promise.withResolvers<void>();
    this.started = started.promise;
    this.#ended = over.promise;
    this.#child.once("spawn", started.resolve);
    this.#child.once("error", (error) => {
      this.#grouped = false;
      started.reject(error);
      over.resolve();
    });
    this.#child.once("exit", () => {
      // The system has just let its number go: only a group that still has a process keeps it.
      this.signalled(0);
      over.resolve();
    });
  }

  /** Has `printed` take what it prints. */
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- what it prints is handed over, which changes it
  printing(printed: Printed): void {
    this.#child.stdout?.setEncoding("utf8");
    this.#child.stdout?.on("data", (text: string) => {
      printed.came(text);
    });
    this.#child.stdout?.once("close", () => {
      // One of its group that outlived it, as a launcher's munus may, has most often ended now too.
      this.signalled(0);
      printed.ended();
    });
  }

  /** Has it and its output keep this process open no longer: a wait for either does, by its timer. */
  loosed(): void {
    this.#child.unref();
    if (this.#child.stdout instanceof Socket) {
      this.#child.stdout.unref();
    }
  }

  /** Whether it has ended, waited for `longest` milliseconds. */
  async over(longest: number): Promise<boolean> {
    const over = await within(this.#ended, longest);
    return over;
  }

  /** Reads no more of its output, which a process that left its group still holds. */
  unread(): void {
    this.#child.stdout?.destroy();
  }

  /**
   * Sends `signal` to its group, none for 0, which only looks for one. A group that a look or a
   * signal found empty, or that was killed, is sent nothing again. One that has emptied since the
   * last look is not known to have: by then its number could be another group's, where the system
   * has gone round all of them. Only a program left unreaped would hold it, and Node reaps each.
   */
  signalled(signal: NodeJS.Signals | 0): void {
    const { pid } = this.#child;
    if (pid === undefined || !this.#grouped) {
      return;
    }
    try {
      process.kill(-pid, signal);
    } catch (error) {
      // `EPERM` is macOS's for a group whose processes have all ended and one is not yet reaped.
      const code = codeOf(error);
      if (code === "ESRCH") {
        this.#grouped = false;
      } else if (code !== "EPERM") {
        throw error;
      }
    }
  }

  /**
   * Kills what is left of its group, which is then signalled no more. Throws an `Error` where the
   * system does not end the program.
   */
  async killed(): Promise<void> {
    this.signalled("SIGKILL");
    if (!(await this.over(WAITS.dies))) {
      throw new Error(
        `\`${this.path}\` still runs ${WAITS.dies / 1000} seconds after \`serve\` asked the system to kill its process group`,
      );
    }
    this.#grouped = false;
  }

  /** Whether it ended with code 0. */
  succeeded(): boolean {
    return this.#child.exitCode === 0;
  }

  /** How it ended. */
  ending(): string {
    const { exitCode, signalCode } = this.#child;
    return signalCode === null
      ? `ended with code ${exitCode}`
      : `was ended by signal ${system.signals[signalCode]}`;
  }
}

/**
 * Ends the group that `program` leads: asked first, and what is left of it killed once `program` has
 * ended and its output is over, or once `WAITS.ends` has passed. Answers whether the output is over.
 */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- what the program prints, which grows as it is read
async function ended(program: Program, printed: Printed): Promise<boolean> {
  try {
    const last = performance.now() + WAITS.ends;
    program.signalled("SIGTERM");
    if (await program.over(WAITS.ends)) {
      await within(printed.over, Math.max(0, last - performance.now()));
    }
    await program.killed();
    const silent = await within(printed.over, WAITS.dies);
    if (!silent) {
      program.unread();
    }
    return silent;
  } finally {
    program.loosed();
  }
}

/** How `program` ended, where it has and its output is over, as a call of its clock says it. */
function endedOf(
  program: Program,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- what the program prints, which grows as it is read
  printed: Printed,
): (longest: number) => Promise<string | undefined> {
  return async (longest) =>
    (await program.over(longest)) && (await within(printed.over, longest))
      ? `\`${program.path}\` ${program.ending()}`
      : undefined;
}

/** What the program says once it is ready. */
interface Ready {
  readonly api: string;
  readonly a2a: string;
  readonly token: string;
}

/**
 * What the first line of `program` says, `server.ready`. For a program that says no such line,
 * throws an `Error` once it has ended, by itself or by `stop`, and has nothing more to say: how it
 * ended where it did so by itself, what its first line was, and the last lines of its standard
 * error, `notes`; or, where that line is the server's refusal of a setting, `Refused`.
 */
async function readied(
  program: Program,
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- what the program prints, which grows as it is read
  printed: Printed,
  who: string,
  { notes, stop }: { readonly notes: number; readonly stop: () => Promise<void> },
): Promise<Ready> {
  const spoke = await within(printed.spoke, WAITS.ready);
  const named = printed.lines.length > 0;
  const { api, a2a, token } = object(printed.line);
  if (named && typeof api === "string" && typeof a2a === "string" && typeof token === "string") {
    return { api, a2a, token };
  }
  const alone = await program.over(spoke && !named ? WAITS.ends : 0);
  let left = "";
  try {
    await stop();
  } catch (error) {
    left = `\n${error instanceof Error ? error.message : String(error)}`;
  }
  const refused = unset(printed.line, GIVEN);
  if (refused !== undefined) {
    refused.message += left;
    throw refused;
  }
  const line = quoted(printed.line);
  let how: string;
  let ending = alone ? `, and ${program.ending()}` : "";
  if (named) {
    const lacks = Object.entries({ api, a2a, token })
      .filter(([, text]) => typeof text !== "string")
      .map(([name]) => `\`${name}\``);
    how = `said \`server.ready\` and gave no text for ${lacks.join(" and ")}`;
  } else if (!spoke) {
    how = `had not said \`server.ready\` after ${WAITS.ready / 1000} seconds, having printed ${line === "" ? "nothing" : line} on standard output`;
  } else if (printed.line !== "") {
    how = `did not say \`server.ready\` as munus does on its first line, which was ${line === "" ? "blank" : line}`;
  } else if (alone) {
    [how, ending] = [`${program.ending()} before it was ready`, ""];
  } else {
    how = "closed its standard output before it was ready";
  }
  throw new Error(
    `${who} ${how}${ending}; ${lastLines(textOf(notes), typeof token === "string" ? token : undefined)}${left}`,
  );
}
