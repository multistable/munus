// SPDX-License-Identifier: Apache-2.0
/**
 * What a program that `./serve` starts prints: its first line, which munus's says that it is ready;
 * the log it then writes; and what an error repeats of a line, `told`: none that names
 * `server.ready` or `token`, nor one that holds the server's token once the helper has read it. A
 * token that a program prints with neither name, before the helper has read it, is repeated as any
 * other word is, since nothing tells it from one. Beside them, how long the helper waits for a
 * program. It names nothing of Node's, and only `serve.ts` imports it, with `clock.ts`: no name of it
 * is the package's.
 */

import { problem } from "./digest.ts";
import { Refused } from "./errors.ts";
import type { Json } from "./json.ts";

/** An object of JSON: a line of the server's log, or an answer of its clock. */
export type Line = { [key: string]: Json };

/**
 * The longest the helper waits, in milliseconds: an object, which a test of the helper shortens, as
 * no caller of the package can.
 */
export const WAITS: {
  /** For a program to say its version: a busy system may take many seconds over a new file. */
  says: number;
  /** For a program to say that it is ready. */
  ready: number;
  /**
   * For a program to end by itself: once a stop asks it to, once it begins with anything but
   * `server.ready`, and once a call of its clock finds no server. It is past the ten seconds that
   * a server gives the calls in flight.
   */
  ends: number;
  /** For a program that was killed to be gone, and then again for its output to close. */
  dies: number;
  /** For a call of the clock: past the ten seconds that the server waits for its courier. */
  moves: number;
} = { says: 60_000, ready: 60_000, ends: 15_000, dies: 5000, moves: 15_000 };

/**
 * The longest a first line with no end may grow, in characters: past what munus says of a server in
 * memory. A program that has printed more is no munus.
 */
export const LONGEST = 65_536;

/** Whether `value` is an object of JSON, neither a list nor `null`. */
function isLine(value: unknown): value is Line {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** The JSON object `text` is; an empty one where it is none. */
export function object(text: string): Line {
  try {
    const read: unknown = JSON.parse(text);
    return isLine(read) ? read : {};
  } catch {
    return {};
  }
}

/** Whether `promise` settles within `ms`, which keeps the process open as it waits. */
export async function within(promise: Promise<void>, ms: number): Promise<boolean> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<false>((resolve) => {
    timer = setTimeout(resolve, ms, false);
  });
  try {
    return await Promise.race([promise.then(() => true), late]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * What a program prints on standard output, handed over as it comes: each whole line of a program
 * whose first is `server.ready`, and of any other the first alone, or what had come of it as it
 * passed `LONGEST` or was cut short.
 */
export class Printed {
  /** The first line, or what has come of it. */
  line = "";
  /** Each line that has come whole, without its end: none where the first is no `server.ready`. */
  readonly lines: string[] = [];
  /** Settles once the first line is whole, or can be no munus's, or the output is over. */
  readonly spoke: Promise<void>;
  /** Settles once no process holds the output any more. */
  readonly over: Promise<void>;
  /** Settles `spoke` and `over`. */
  readonly #settles: { readonly spoke: () => void; readonly over: () => void };
  /** What has come of the line that is not whole yet. */
  #rest = "";
  #spoken = false;
  #kept = true;

  constructor() {
    const spoke = Promise.withResolvers<void>();
    const over = Promise.withResolvers<void>();
    this.spoke = spoke.promise;
    this.over = over.promise;
    this.#settles = { spoke: spoke.resolve, over: over.resolve };
  }

  /** Takes `text`, what the program printed next. */
  came(text: string): void {
    if (!this.#kept) {
      return;
    }
    const whole = (this.#rest + text).split("\n");
    this.#rest = whole.pop() ?? "";
    const [first] = whole;
    if (!this.#spoken) {
      this.line = first === undefined ? this.#rest : `${first}\n`;
      this.#spoken = first !== undefined || this.#rest.length > LONGEST;
      this.#kept =
        !this.#spoken || (first !== undefined && object(first)["event"] === "server.ready");
    }
    if (this.#kept) {
      this.lines.push(...whole);
    } else {
      this.#rest = "";
    }
    if (this.#spoken) {
      this.#settles.spoke();
    }
  }

  /** Takes that no process holds the output any more. */
  ended(): void {
    this.#settles.spoke();
    this.#settles.over();
  }

  /**
   * The lines of the log, each parsed anew: the first is `server.ready`, without its `token`; what
   * is no JSON object, as a launcher may print, is left out.
   */
  get log(): Line[] {
    const [ready, ...rest] = this.lines
      .map((line) => object(line))
      .filter((line) => Object.keys(line).length > 0);
    if (ready === undefined) {
      return [];
    }
    const { token: _, ...said } = ready;
    return [said, ...rest];
  }
}

/** The first line of `text` that is not blank. */
function firstOf(text: string): string {
  return (
    text
      .split(/\r?\n/u)
      .map((line) => line.trim())
      .find((line) => line !== "") ?? ""
  );
}

/**
 * `line` as an error tells it: itself, or, where it may hold the server's token, why it is not
 * repeated: it names `server.ready`, or `token` in any case, or holds `token`, the server's where it
 * was read.
 */
function told(line: string, token = ""): string {
  if (line.includes("server.ready")) {
    return "(a line that names `server.ready`, not repeated as it may hold the token)";
  }
  return /token/iu.test(line) || (token !== "" && line.includes(token))
    ? "(a line that names `token`, not repeated as it may hold the token)"
    : line;
}

/** The first line of `printed` that is not blank, as an error tells it, cut to 200 characters. */
export function quoted(printed: string): string {
  const line = firstOf(printed);
  return line !== "" && told(line) === line ? `\`${line.slice(0, 200)}\`` : told(line);
}

/**
 * What an error says of `notes`, what a program wrote on standard error: its last five lines, each
 * as `told` tells it, `token` the server's where it was read.
 */
export function lastLines(notes: string, token?: string): string {
  const lines = notes.replace(/\r?\n$/u, "").split(/\r?\n/u);
  return notes === ""
    ? "it wrote nothing on standard error"
    : [
        "its last lines on standard error:",
        ...lines.slice(-5).map((line) => told(line, token)),
      ].join("\n");
}

/**
 * The refusal of a setting that `line` holds, a program's first line, as the client's own error,
 * with a line of the change that the server asks for, `given` saying which variables hold the
 * settings; `undefined` where the line is no such refusal.
 */
export function unset(line: string, given: string): Refused | undefined {
  const said = object(line);
  const error = said["error"];
  if (!isLine(error) || error["reason"] !== "settings_refused") {
    return undefined;
  }
  const { message: title, details, answers } = error;
  const own = problem("settings_refused", isLine(details) ? details : {});
  const refused = new Refused({
    ...own,
    title: typeof title === "string" ? title : own.title,
    fix: typeof said["fix"] === "string" ? said["fix"] : own.fix,
    ...(typeof answers === "string" ? { answers } : {}),
  });
  const { change } = refused.details;
  refused.message += typeof change === "string" ? `\n${given}: ${change}` : `\n${given}`;
  return refused;
}
