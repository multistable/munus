// SPDX-License-Identifier: Apache-2.0
/**
 * The package's check: the package as a consumer gets it. It builds `src/` alone and packs the
 * build as the registry would hold it, in a folder of its own outside the member, then judges the
 * packed tarball: publint, on its fields and files; attw, under `--profile esm-only`, on whether its
 * types resolve as its code does; no dependency at run time in `package.json`; and a consumer,
 * `tests/consumer/`, compiled against the unpacked package under each of its three
 * configurations, each with the package's declarations checked. The main entry is compiled under
 * the compiler's defaults but `strict`, and under the strictest, each with no types of Node's, as
 * code that runs where `fetch` does finds it; `./serve`, which runs on Node alone, under the
 * strictest with Node's types, linked from the member's install. `tests/consumer/deep.ts` holds a
 * deep import that the package's exports refuse, by a directive that is itself an error where the
 * import resolves.
 *
 * Run from `sdk/typescript`: `node check.ts`. It prints one line for each fault,
 * `<path>:<line>: <checker>: <message>`, the path from the member, and exits 1 where it printed
 * any; 0 where it printed none; 2, saying why on standard error, where a step could not run.
 */

import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, relative } from "node:path";

import { publint } from "publint";
import { formatMessage } from "publint/utils";

const HERE: string = import.meta.dirname;

/** The member's programs, by their path in its install. */
const LINKED: string = join(HERE, "node_modules", ".bin");

/** The consumer's three configurations, each compiled: two of the main entry, and `./serve`'s. */
const CONSUMERS: readonly string[] = [
  "tsconfig.default.json",
  "tsconfig.strictest.json",
  "tsconfig.serve.json",
];

/** Node's types, which `./serve`'s configuration reads: the member's, by their path in its install. */
const NODE_TYPES: string = join("node_modules", "@types", "node");

/** The resolutions that `--profile esm-only` leaves unjudged: a package that is ESM alone. */
const UNJUDGED: ReadonlySet<string> = new Set(["node10", "node16-cjs"]);

/** The fields of `package.json` whose packages a consumer's install fetches, a peer's too. */
const AT_RUN_TIME: readonly string[] = ["dependencies", "optionalDependencies", "peerDependencies"];

/** Where the consumer finds the package: its name under the consumer's `node_modules`. */
const INSTALLED: string = join("node_modules", "@munus", "client");

/** The field `key` of `value`, where `value` is an object that has one. */
function field(value: unknown, key: string): unknown {
  return typeof value === "object" && value !== null ? Reflect.get(value, key) : undefined;
}

/** `value` where it is a text, or nothing. */
function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}

/** Where a fault is said to be, from the member, and what its message adds of where it was met. */
interface Place {
  readonly at: string;
  readonly note: string;
}

/** A step that could not run, which no fault of the package explains. */
class Stopped extends Error {}

/** The program `name`, run with `args` in `folder`: what it printed, and its code. */
function run(name: string, args: readonly string[], folder: string): Ran {
  const ran = spawnSync(name, args, { cwd: folder, encoding: "utf8" });
  if (ran.error !== undefined || ran.status === null) {
    throw new Stopped(`\`${name}\` could not run: ${ran.error?.message ?? "a signal ended it"}`);
  }
  return { stdout: ran.stdout, out: `${ran.stdout}${ran.stderr}`, code: ran.status };
}

/** What a program printed: on standard output, and on both outputs joined; and its code. */
interface Ran {
  readonly stdout: string;
  readonly out: string;
  readonly code: number;
}

/** `printed` read as JSON, or the step that read it stopped, saying what `ran` printed. */
function report(printed: string, ran: Ran, name: string): unknown {
  try {
    const read: unknown = JSON.parse(printed);
    return read;
  } catch {
    throw new Stopped(`${name} printed no report that reads as JSON: ${ran.out.trim()}`);
  }
}

/** The line of `source` that names `key` as a field, counted from 1; the first where none does. */
function lineOf(source: string, key: string): number {
  const index = source.split("\n").findIndex((line) => line.includes(`"${key}":`));
  return index + 1 || 1;
}

/**
 * The compiler's errors in what it printed, each a fault: where `place` says it is, then its code
 * and its message, with the lines it indents below joined to it. An error that names no file is
 * its configuration's, `config`, from the folder where it ran, and is said at its first line.
 */
function compiled(
  out: string,
  config: string,
  place: (path: string, line: number) => Place,
): string[] {
  const checker = `tsc (${basename(config)})`;
  const errors: string[] = [];
  for (const line of out.split("\n")) {
    const error = /^(?:(.+)\((\d+),\d+\): )?error (TS\d+): (.*)$/u.exec(line);
    if (error !== null) {
      const [, path = config, at = "1", code = "", message = ""] = error;
      const { at: where, note } = place(path, Number(at));
      errors.push(`${where}: ${checker}: ${note}${code}: ${message}`);
    } else if (/^\s+\S/u.test(line) && errors.length > 0) {
      errors[errors.length - 1] += ` ${line.trim()}`;
    }
  }
  return errors;
}

/** Builds `src/` into `folder`'s `package/` and packs it there: the tarball's path, or faults. */
function packed(folder: string): string | string[] {
  const into = join(folder, "package");
  const built = run(
    join(LINKED, "tsc"),
    ["--project", "tsconfig.build.json", "--outDir", join(into, "dist"), "--pretty", "false"],
    HERE,
  );
  if (built.code !== 0) {
    const errors = compiled(built.out, "tsconfig.build.json", (path, line) => ({
      at: `${path}:${line}`,
      note: "",
    }));
    if (errors.length === 0) {
      throw new Stopped(`the build ended with code ${built.code}: ${built.out.trim()}`);
    }
    return errors;
  }
  copyFileSync(join(HERE, "package.json"), join(into, "package.json"));
  const pack = run("pnpm", ["pack", "--ignore-scripts", "--pack-destination", folder], into);
  const tarball = readdirSync(folder).find((file) => file.endsWith(".tgz"));
  if (pack.code !== 0 || tarball === undefined) {
    throw new Stopped(`\`pnpm pack\` ended with code ${pack.code}: ${pack.out.trim()}`);
  }
  return join(folder, tarball);
}

/** What publint finds in the tarball at `path`, each at the line of the field it names. */
async function linted(path: string, manifest: string): Promise<string[]> {
  const bytes = readFileSync(path);
  const tarball = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  const { messages, pkg } = await publint({ pack: { tarball }, level: "warning", strict: true });
  const found: string[] = [];
  for (const message of messages) {
    const said = formatMessage(message, pkg, { color: false }) ?? message.code;
    found.push(`package.json:${lineOf(manifest, message.path[0] ?? "")}: publint: ${said}`);
  }
  return found;
}

/** What attw finds of the tarball at `path` under `--profile esm-only`, at the line of `exports`. */
function resolved(path: string, manifest: string): string[] {
  const ran = run(join(LINKED, "attw"), [path, "--profile", "esm-only", "--format", "json"], HERE);
  const problems = field(field(report(ran.stdout, ran, "attw"), "analysis"), "problems");
  if (!Array.isArray(problems) || ran.code > 1) {
    throw new Stopped(`attw ended with code ${ran.code} and no report: ${ran.out.trim()}`);
  }
  const found = problems
    .map((problem: unknown) =>
      ["kind", "entrypoint", "resolutionKind"].map((key) => text(field(problem, key))),
    )
    .filter(([, , resolution]: readonly string[]) => !UNJUDGED.has(resolution ?? ""));
  if (ran.code === 1 && found.length === 0) {
    throw new Stopped(`attw ended with code 1 and named no problem: ${ran.out.trim()}`);
  }
  return found.map(
    ([kind, entrypoint, resolution]: readonly string[]) =>
      `package.json:${lineOf(manifest, "exports")}: attw: ${kind} at \`${entrypoint}\` under ${resolution}`,
  );
}

/** Each field of `manifest` that a consumer's install would fetch a package for. */
function fetched(manifest: string): string[] {
  const fields: unknown = JSON.parse(manifest);
  return AT_RUN_TIME.filter((key) => {
    const named = field(fields, key);
    return typeof named === "object" && named !== null && Object.keys(named).length > 0;
  }).map(
    (key) =>
      `package.json:${lineOf(manifest, key)}: dependencies: \`${key}\` names a package a consumer would fetch at run time; the package has none`,
  );
}

/** What the compiler finds of `tests/consumer/` against the package unpacked from `tarball`. */
function consumed(folder: string, tarball: string): string[] {
  const consumer = join(folder, "consumer");
  const installed = join(consumer, INSTALLED);
  mkdirSync(installed, { recursive: true });
  const unpacked = run(
    "tar",
    ["-xzf", tarball, "-C", installed, "--strip-components", "1"],
    folder,
  );
  if (unpacked.code !== 0) {
    throw new Stopped(`\`tar\` could not unpack the package: ${unpacked.out.trim()}`);
  }
  const source = join(HERE, "tests", "consumer");
  for (const file of readdirSync(source)) {
    copyFileSync(join(source, file), join(consumer, file));
  }
  mkdirSync(join(consumer, "node_modules", "@types"));
  symlinkSync(realpathSync(join(HERE, NODE_TYPES)), join(consumer, NODE_TYPES), "dir");
  // A path from the consumer: one of its files, or one of the package's declarations, said at
  // the module of `src/` it declares, whose lines its declaration does not keep.
  const place = (path: string, line: number): Place => {
    if (!path.startsWith(INSTALLED)) {
      return { at: `${relative(HERE, join(source, path))}:${line}`, note: "" };
    }
    const declared = relative(installed, join(consumer, path));
    const module = declared.replace(/^dist\//u, "src/").replace(/\.d\.ts$/u, ".ts");
    return { at: `${module}:1`, note: `in the package's \`${declared}\`, line ${line}: ` };
  };
  return CONSUMERS.flatMap((config) => {
    const ran = run(join(LINKED, "tsc"), ["--project", config, "--pretty", "false"], consumer);
    const errors = compiled(ran.out, config, place);
    if (ran.code !== 0 && errors.length === 0) {
      throw new Stopped(
        `the consumer's \`${config}\` ended with code ${ran.code}: ${ran.out.trim()}`,
      );
    }
    return errors;
  });
}

/**
 * Each fault of the package as a consumer gets it, as each step finds it, so that a step that
 * stops leaves those found before it; the work done in a folder then removed.
 */
async function* judged(): AsyncGenerator<string> {
  const folder = mkdtempSync(join(tmpdir(), "munus-client-check-"));
  try {
    const manifest = readFileSync(join(HERE, "package.json"), "utf8");
    yield* fetched(manifest);
    const tarball = packed(folder);
    if (typeof tarball !== "string") {
      yield* tarball;
      return;
    }
    yield* await linted(tarball, manifest);
    yield* resolved(tarball, manifest);
    yield* consumed(folder, tarball);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/**
 * Prints each fault; 1 where there is one, 0 where none, 2 where a step could not run, beside
 * the faults found before it.
 */
async function main(): Promise<number> {
  let found = 0;
  try {
    for await (const fault of judged()) {
      process.stdout.write(`${fault}\n`);
      found += 1;
    }
  } catch (error) {
    if (!(error instanceof Stopped)) {
      throw error;
    }
    process.stderr.write(`The package's check could not run: ${error.message}\n`);
    return 2;
  }
  return found > 0 ? 1 : 0;
}

process.exitCode = await main();
