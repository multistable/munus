// SPDX-License-Identifier: Apache-2.0
/**
 * Programs that are no munus, or not one that behaves, for the tests of `serve`: shell scripts that
 * say a version and then do what a test tells them to; and the folder `serve` makes its own in, the
 * shorter waits, and the processes that a test looks for once `serve` is done with them.
 */

import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after } from "node:test";
import type { TestContext } from "node:test";
import { setTimeout as rest } from "node:timers/promises";

import { WAITS } from "../src/printed.ts";
import { serve } from "../src/serve.ts";
import type { ServeOptions, Served } from "../src/serve.ts";
import { OWN } from "./stamped.ts";

/** The program the stage names, which the suite runs. */
export const MUNUS: string = process.env["MUNUS_BIN"] ?? "";

/** What a munus of the client's version prints for `--version`. */
export const SAYS: string = JSON.stringify({ ok: true, result: { version: OWN } });

/** What a program that says no more than munus's first line hands over: nothing listens there. */
export const NOWHERE = "http://127.0.0.1:1";

/** A shell's text that says, as munus does, that it is ready, at an address where nothing listens. */
export const READY: string = `echo '${JSON.stringify({ event: "server.ready", api: NOWHERE, a2a: NOWHERE, token: "t" })}'`;

/** A shell's text that runs on, longer than any test. */
export const RUNS_ON = "exec sleep 60";

/** A shell's text that says, by a file, that it wrote all it does: `shortened` waits for it. */
export const WROTE = 'touch "$0.wrote"';

/** The folder that holds the file's programs, removed once its tests end. */
const HOME = mkdtempSync(join(tmpdir(), "programs-"));

/** The helper's own waits. */
const LONG: Readonly<typeof WAITS> = { ...WAITS };

/** How many programs the file made. */
let made = 0;

after(() => {
  rmSync(HOME, { recursive: true, force: true });
});

/**
 * The one program each of `script`'s is: it keeps its process's number, then runs the shell's text
 * kept beside the name it is run by, in `.says` for `--version` and in `.does` for anything else.
 * One file for all, run once here, since a busy macOS may hold the first run of a new program for
 * many seconds, which are then no test's own.
 */
const SHELL = join(HOME, "shell");
writeFileSync(
  SHELL,
  '#!/bin/sh\necho $$ >> "$0.ran"\nif [ "$1" = --version ]; then\n. "$0.says"\nelse\n. "$0.does"\nfi\n',
);
chmodSync(SHELL, 0o755);
spawnSync(SHELL, { stdio: "ignore" });

/** A program that runs `says` for `--version` and `does` for anything else: its path. */
export function script(says: string, does = 'touch "$0.served"'): string {
  made += 1;
  const path = join(HOME, `program-${made}`);
  symlinkSync(SHELL, path);
  writeFileSync(`${path}.says`, `${says}\n`);
  writeFileSync(`${path}.does`, `${does}\n`);
  return path;
}

/** A program that says the client's own version, and runs `does` to serve. */
export function serving(does: string): string {
  return script(`echo '${SAYS}'`, does);
}

/** Whether `program` was run to serve, where it is one that marks it. */
export function wasServed(program: string): boolean {
  return existsSync(`${program}.served`);
}

/** The number that `program` kept in its file `.<name>`, waited for five seconds. */
export async function kept(program: string, name: string): Promise<number> {
  const last = performance.now() + 5000;
  for (;;) {
    const number = existsSync(`${program}.${name}`)
      ? Number(readFileSync(`${program}.${name}`, "utf8"))
      : 0;
    if (number > 0 || performance.now() > last) {
      return number;
    }
    // oxlint-disable-next-line no-await-in-loop -- another process writes the file, when it does
    await rest(10);
  }
}

/** Whether the process `number` still runs, given five seconds to be gone. */
export async function runs(number: number): Promise<boolean> {
  const last = performance.now() + 5000;
  while (performance.now() < last) {
    try {
      process.kill(number, 0);
    } catch {
      return false;
    }
    // oxlint-disable-next-line no-await-in-loop -- the system ends the process, when it does
    await rest(10);
  }
  return true;
}

/** How many processes `program` was, and how many of them still run. */
export async function ran(program: string): Promise<readonly [number, number]> {
  const numbers = readFileSync(`${program}.ran`, "utf8").trim().split("\n").map(Number);
  const left = await Promise.all(numbers.map((number) => runs(number)));
  return [numbers.length, left.filter(Boolean).length];
}

/** An empty folder, which `serve` makes its own folder in until the test ends. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test, which undoes it
export function folderOf(test: TestContext): string {
  const folder = mkdtempSync(join(HOME, "made-"));
  setting(test, "TMPDIR", folder);
  return folder;
}

/** The variables each test has set, each as it was before. */
const BEFORE = new WeakMap<TestContext, Map<string, string | undefined>>();

/** Sets the variable `name` to `value`, or unsets it, until the test ends. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test, which undoes it
export function setting(test: TestContext, name: string, value: string | undefined): void {
  let before = BEFORE.get(test);
  if (before === undefined) {
    const first = new Map<string, string | undefined>();
    BEFORE.set(test, first);
    before = first;
    test.after(() => {
      for (const [variable, was] of first) {
        put(variable, was);
      }
    });
  }
  if (!before.has(name)) {
    before.set(name, process.env[name]);
  }
  put(name, value);
}

/** Sets the variable `name` to `value`, or unsets it. */
function put(name: string, value: string | undefined): void {
  if (value === undefined) {
    Reflect.deleteProperty(process.env, name);
  } else {
    process.env[name] = value;
  }
}

/**
 * Shortens the helper's waits to `waits`, in milliseconds, until the test ends. A program that says
 * by `WROTE` that it wrote all it does is waited for first, ten seconds at the longest, where the
 * wait for its first line starts, so that a short one is never too short for a busy system.
 */
export function shortened(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test, which undoes it
  test: TestContext,
  waits: Readonly<Partial<typeof WAITS>>,
  program?: string,
): void {
  waiting({ ...LONG, ...waits });
  if (program !== undefined) {
    const ready = WAITS.ready;
    Object.defineProperty(WAITS, "ready", {
      configurable: true,
      enumerable: true,
      get: () => {
        const cell = new Int32Array(new SharedArrayBuffer(4));
        const last = performance.now() + 10_000;
        while (!existsSync(`${program}.wrote`) && performance.now() < last) {
          Atomics.wait(cell, 0, 0, 10);
        }
        return ready;
      },
    });
  }
  test.after(() => {
    waiting(LONG);
  });
}

/** Has the helper wait as `waits` says. */
function waiting(waits: Readonly<typeof WAITS>): void {
  Object.defineProperty(WAITS, "ready", { value: waits.ready, writable: true });
  Object.assign(WAITS, waits);
}

/** A server that `serve` starts with `options`, stopped as the test ends. */
export async function servedTo(
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test, which stops it
  test: TestContext,
  options: ServeOptions,
): Promise<Served> {
  const served = await serve(options);
  test.after(() => served.stop());
  return served;
}

/** The message of the error `promise` rejects with, and its name before it; or that it did not. */
export async function said(promise: Promise<unknown>): Promise<string> {
  try {
    await promise;
    return "no error";
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : String(error);
  }
}

/** Whether a server answers at `api` within five seconds: a stopped one never does. */
export async function answers(api: string): Promise<boolean> {
  try {
    const answer = await fetch(`${api}/livez`, { signal: AbortSignal.timeout(5000) });
    return answer.status === 200;
  } catch {
    return false;
  }
}

/** What a Node process that ran `code` did: its code, or its signal, and what it printed. */
export interface Child {
  readonly ended: number | string | null;
  readonly out: string;
  readonly error: string;
}

/** A module's text that has a process asked to end exit, which ends the servers it started. */
const EXITS = 'process.once("SIGTERM", () => process.exit(9));';

/**
 * Runs `code`, a module's text, in a Node process of its own, in `folder`, with the variables
 * `env` alone, and with `flags`; it is asked to end after 20 seconds, and killed five later.
 */
export async function child(
  code: string,
  folder: string,
  env: Readonly<Record<string, string>>,
  flags: readonly string[] = [],
): Promise<Child> {
  const running = spawn(
    process.execPath,
    [...flags, "--input-type=module", "--eval", `${EXITS}\n${code}`],
    {
      cwd: folder,
      env,
      stdio: ["ignore", "pipe", "pipe"],
    },
  );
  const late = [
    setTimeout(() => {
      running.kill("SIGTERM");
    }, 20_000),
    setTimeout(() => {
      running.kill("SIGKILL");
    }, 25_000),
  ];
  let [out, error] = ["", ""];
  running.stdout.setEncoding("utf8").on("data", (text: string) => {
    out += text;
  });
  running.stderr.setEncoding("utf8").on("data", (text: string) => {
    error += text;
  });
  await once(running, "close");
  for (const timer of late) {
    clearTimeout(timer);
  }
  return { ended: running.signalCode ?? running.exitCode, out, error };
}

/** The flags that have a process of `child` read the client's version as the suite does. */
export const STAMPED: readonly string[] = ["--import", new URL("stamped.ts", import.meta.url).href];

/** A module's text that imports `serve` from the sources. */
export const IMPORTS: string = `const { serve } = await import(${JSON.stringify(new URL("../src/serve.ts", import.meta.url).href)});`;
