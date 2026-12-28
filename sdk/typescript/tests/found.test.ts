// SPDX-License-Identifier: Apache-2.0
/**
 * The munus that `serve` starts: how it is found, and that it is held to the client's own version
 * before it serves. A program that is no such munus is a script, which says a version, or not.
 */

import assert from "node:assert/strict";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import type { TestContext } from "node:test";

import { serve } from "../src/serve.ts";
import {
  MUNUS,
  RUNS_ON,
  SAYS,
  answers,
  child,
  folderOf,
  kept,
  ran,
  runs,
  said,
  script,
  setting,
  shortened,
  wasServed,
} from "./programs.ts";
import { OWN, stamped } from "./stamped.ts";

/** How each refusal of a program ends: what `serve` starts. */
const ONLY = `\`serve\` starts only the munus of the client's own version, ${OWN}`;

/** The package's sources. */
const SOURCES = join(import.meta.dirname, "..", "src");

/**
 * A folder of `folder` that holds the package's sources beside a `package.json` stamped `version`,
 * as an install lays them, and beside it an empty folder and a folder `bin` that holds `munus`.
 */
function installed(folder: string, version: string): { site: string; empty: string; bin: string } {
  const [site, empty, bin] = [join(folder, "site"), join(folder, "empty"), join(folder, "bin")];
  cpSync(SOURCES, join(site, "src"), { recursive: true });
  writeFileSync(join(site, "package.json"), stamped(version));
  mkdirSync(empty);
  mkdirSync(bin);
  symlinkSync(MUNUS, join(bin, "munus"));
  return { site, empty, bin };
}

/** A module's text that starts a server from the package in `site`, and prints whether it answers. */
function starts(site: string): string {
  return `const { serve } = await import(${JSON.stringify(join(site, "src", "serve.ts"))});
const served = await serve();
console.log(served.api, (await fetch(served.api + "/livez")).status);`;
}

/**
 * The helper is the package's own: installed, it starts munus from a folder that holds nothing.
 *
 * Scenario: the package's sources and a stamped `package.json`, copied to a folder of their own; a
 * Node process in an empty folder starts a server and ends, never stopping it. The program is named
 * by `MUNUS_BIN`, whole, then from that folder; then it is `munus` on the path, after a folder that
 * holds none, and a folder named `munus`.
 *
 * Expected behavior:
 * - each process ends with 0, having printed the server's address and its answer to `/livez`, 200;
 * - once it has ended, nothing answers there.
 */
test("an installed client serves munus with no repository", async (t) => {
  const folder = folderOf(t);
  const { site, empty, bin } = installed(folder, OWN);
  mkdirSync(join(folder, "none", "munus"), { recursive: true });
  const ways = [
    { MUNUS_BIN: MUNUS },
    { MUNUS_BIN: join("..", "bin", "munus") },
    { PATH: [empty, join(folder, "none"), bin].join(":") },
  ];

  const processes = await Promise.all(ways.map((env) => child(starts(site), empty, env)));

  assert.deepEqual(
    processes.map(({ ended, out, error }) => [ended, out.split(" ")[1], error]),
    ways.map(() => [0, "200\n", ""]),
  );
  const left = await Promise.all(processes.map(({ out }) => answers(out.split(" ")[0] ?? "")));
  assert.deepEqual(left, [false, false, false]);
});

/**
 * A program that is not found is said by what named it and what was looked for.
 *
 * Scenario: `program` names a file that is not there, then a folder, then nothing, an empty text;
 * `MUNUS_BIN` names a file that is not there; and nothing names one, `MUNUS_BIN` empty and then
 * unset, the path holding a `munus` that no one may run.
 *
 * Expected behavior:
 * - each rejects with an `Error`, its words asserted whole;
 * - no folder is made.
 */
test("a program that is not found is said by what named it", async (t) => {
  const made = folderOf(t);
  const path = mkdtempSync(join(dirname(made), "path-"));
  writeFileSync(join(path, "munus"), "", { mode: 0o600 });
  const absent = join(path, "absent");
  setting(t, "PATH", path);

  setting(t, "MUNUS_BIN", absent);
  const named = [
    await said(serve({ program: absent })),
    await said(serve({ program: path })),
    await said(serve({ program: "" })),
    await said(serve()),
  ];
  setting(t, "MUNUS_BIN", "");
  const empty = await said(serve());
  setting(t, "MUNUS_BIN", undefined);
  const unset = await said(serve());

  const ends = "and `serve` finds no file there: it is the path of the munus to start";
  assert.deepEqual(named, [
    `Error: \`program\` names \`${absent}\`, ${ends}`,
    `Error: \`program\` names \`${path}\`, ${ends}`,
    `Error: \`program\` names \`${process.cwd()}\`, ${ends}`,
    `Error: \`MUNUS_BIN\` names \`${absent}\`, ${ends}`,
  ]);
  const none =
    "Error: no `munus` on the path: install munus, or name the program with `MUNUS_BIN` or `program`";
  assert.deepEqual([empty, unset], [none, none]);
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A munus of any version but the client's own is refused before it serves, whatever its version
 * looks like.
 *
 * Scenario: `MUNUS_BIN` names a program that says another version for `--version`: an earlier
 * release, the client's own with a part more, with a build's suffix, as PyPI spells one, and one of
 * no form that a release has.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole: both versions, what named the
 *   program, and the version it starts;
 * - the program was never run to serve, and no folder is made.
 */
test("a munus of another version is refused", async (t) => {
  const made = folderOf(t);
  const others = ["0.0.1", `${OWN}.1`, `${OWN}+build`, "0.1.0a11", "soon"];
  const programs = others.map((version) =>
    script(`echo '${JSON.stringify({ result: { version } })}'`),
  );

  const words: string[] = [];
  for (const program of programs) {
    setting(t, "MUNUS_BIN", program);
    // oxlint-disable-next-line no-await-in-loop -- each names its program by the one variable
    words.push(await said(serve()));
  }

  assert.deepEqual(
    words,
    others.map(
      (version, index) =>
        `Error: \`${programs[index]}\` (from \`MUNUS_BIN\`) is munus ${version} and this client is @munus/client ${OWN}: ${ONLY}`,
    ),
  );
  assert.deepEqual(
    programs.map((program) => wasServed(program)),
    others.map(() => false),
  );
  assert.deepEqual(readdirSync(made), []);
});

/** What a munus older than `--version` prints for it. */
const OLDER =
  '{"ok":false,"command":"describe","error":{"code":"usage","reason":"unknown_option"}}';

/** Each program that says no version of munus: what it does for `--version`, and how that is said. */
const VERSIONLESS: readonly (readonly [string, string])[] = [
  ["echo hello; echo again", "ended with code 0, having printed `hello`"],
  [`echo '${OLDER}'; exit 2`, `ended with code 2, having printed \`${OLDER}\``],
  ["echo broken >&2; exit 7", "ended with code 7, having printed `broken`"],
  ["exit 1", "ended with code 1, having printed nothing"],
  ["kill -9 $$", "was ended by signal 9, having printed nothing"],
  [`echo '${SAYS}'; exit 1`, `ended with code 1, having printed \`${SAYS}\``],
  [
    `echo '{"result":{"version":1}}'`,
    'ended with code 0, having printed `{"result":{"version":1}}`',
  ],
  ["printf 'x%.0s' $(seq 300)", `ended with code 0, having printed \`${"x".repeat(200)}\``],
];

/**
 * A program that says no version of munus is refused before it serves, by how it ended and what it
 * printed.
 *
 * Scenario: `program` names a script that, run with `--version`, prints something else, is refused
 * as an older munus is, fails with a line on standard error or with none, is killed, says the
 * client's version and fails, says a number, or prints 300 characters.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole, what was printed cut to a line of 200
 *   characters;
 * - the program was run once, never to serve, no folder is made, and it runs no more.
 */
test("a program that says no version of munus is refused", async (t) => {
  const made = folderOf(t);
  const programs = VERSIONLESS.map(([says]) => script(says));

  const words = await Promise.all(programs.map((program) => said(serve({ program }))));

  assert.deepEqual(
    words,
    VERSIONLESS.map(
      ([, how], index) =>
        `Error: \`${programs[index]}\` (from \`program\`) did not say a version of munus: run with \`--version\`, it ${how}; ${ONLY}`,
    ),
  );
  assert.deepEqual(
    programs.map((program) => wasServed(program)),
    programs.map(() => false),
  );
  assert.deepEqual(
    await Promise.all(programs.map((program) => ran(program))),
    programs.map(() => [1, 0]),
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A program that never says its version is waited for no longer than the helper's longest wait, and
 * is ended.
 *
 * Scenario: `program` names a script that runs on in silence for `--version`, and ignores `SIGTERM`;
 * the longest it may take is a fifth of a second.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole;
 * - the program runs no more, and no folder is made.
 */
test("a program that never says its version is ended", async (t) => {
  const made = folderOf(t);
  shortened(t, { says: 200 });
  const program = script(`trap '' TERM; ${RUNS_ON}`);

  const words = await said(serve({ program }));

  assert.equal(
    words,
    `Error: \`${program}\` (from \`program\`) did not say a version of munus: run with \`--version\`, it had not ended after 0.2 seconds; ${ONLY}`,
  );
  assert.deepEqual(readdirSync(made), []);
  assert.equal(wasServed(program), false);
});

/**
 * A program that has said its version and ended has said it, whatever it started beside: that is
 * ended, and its version is read.
 *
 * Scenario: `program` names a script that starts a process which holds its output, says the client's
 * version and ends; run to serve, it fails.
 *
 * Expected behavior:
 * - `serve` rejects for its not being ready, its version taken;
 * - the process it started runs no more.
 */
test("a program that says its version and leaves another running is taken at its word", async (t) => {
  folderOf(t);
  const program = script(`sleep 60 & echo $! > "$0.left"; echo '${SAYS}'`, "exit 1");

  const words = await said(serve({ program }));

  assert.match(words, /ended with code 1 before it was ready/u);
  assert.equal(await runs(await kept(program, "left")), false);
});

/** A shell's text that keeps the modes of the files it writes to, its output's and its errors'. */
const MODES = `"${process.execPath}" -e 'const { fstatSync, writeFileSync } = require("node:fs"); writeFileSync(process.argv[1], [1, 2].map((file) => (fstatSync(file).mode & 0o777).toString(8)).join(" "));' "$0.modes"`;

/**
 * What a program prints for its version is written where no other user of the machine may read it.
 *
 * Scenario: a program that keeps the modes of its standard output and its standard error as it says
 * its version.
 *
 * Expected behavior:
 * - each is a file that its owner alone may read and write.
 */
test("what a program prints is its owner's alone", async (t) => {
  folderOf(t);
  const program = script(`${MODES}; echo '${SAYS}'`, "exit 1");

  await said(serve({ program }));

  assert.equal(readFileSync(`${program}.modes`, "utf8"), "600 600");
});

/**
 * A file that the system cannot start is refused, with the system's own code.
 *
 * Scenario: `program` names a file that no one may run; then a script whose interpreter is not
 * there.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole, and no folder is made.
 */
test("a file the system cannot start is refused", async (t) => {
  const made = folderOf(t);
  const folder = mkdtempSync(join(dirname(made), "files-"));
  const [closed, orphan] = [join(folder, "closed"), join(folder, "orphan")];
  writeFileSync(closed, "exit 3\n", { mode: 0o400 });
  writeFileSync(orphan, `#!${join(folder, "absent")}\n`, { mode: 0o755 });

  const words = [await said(serve({ program: closed })), await said(serve({ program: orphan }))];

  const how = "did not say a version of munus: run with `--version`, it could not be started:";
  assert.deepEqual(words, [
    `Error: \`${closed}\` (from \`program\`) ${how} EACCES; ${ONLY}`,
    `Error: \`${orphan}\` (from \`program\`) ${how} ENOENT; ${ONLY}`,
  ]);
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A file that may be run and says no interpreter is refused, whatever the system makes of it: macOS
 * does not start it, and Linux's C library may hand it to `/bin/sh`, by which it fails.
 *
 * Scenario: `program` names a file whose one line is a shell's `exit 3`, with no `#!`.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error` that names the file, what named it, and the version it starts;
 *   how the file ended is the system's to say, and is not asserted;
 * - no folder is made.
 */
test("a file with no interpreter is refused", async (t) => {
  const made = folderOf(t);
  const text = join(mkdtempSync(join(dirname(made), "files-")), "text");
  writeFileSync(text, "exit 3\n", { mode: 0o755 });

  const words = await said(serve({ program: text }));

  const begins = `Error: \`${text}\` (from \`program\`) did not say a version of munus: run with \`--version\`, it `;
  assert.ok(words.startsWith(begins) && words.endsWith(`; ${ONLY}`), words);
  assert.deepEqual(readdirSync(made), []);
});

/** What a client that no release stamped says. */
const UNSTAMPED =
  "this `@munus/client` is not installed from a release, so it has no version to match a munus to: `serve` needs one that is";

/**
 * A client that no release stamped has no version, and starts no munus; stamped, it does.
 *
 * Scenario: the package's sources in a folder of their own, the `package.json` beside them the
 * repository's, then none, then one stamped with the munus's version; `MUNUS_BIN` names that munus.
 *
 * Expected behavior:
 * - with the first two, `serve` rejects with an `Error`, its words asserted whole;
 * - with the last, a server answers.
 */
test("a client that no release stamped starts nothing", async (t) => {
  const folder = folderOf(t);
  const { site, empty } = installed(folder, "0.0.0");
  const env = { MUNUS_BIN: MUNUS };
  const code = `try {${starts(site).replaceAll("const ", "var ")}} catch (error) { console.log(error.message); }`;

  const repository = await child(code, empty, env);
  writeFileSync(join(site, "package.json"), '{"type":"module"}');
  const bare = await child(code, empty, env);
  writeFileSync(join(site, "package.json"), stamped(OWN));
  const released = await child(code, empty, env);

  assert.deepEqual([repository.out, bare.out], [`${UNSTAMPED}\n`, `${UNSTAMPED}\n`]);
  assert.match(released.out, /^http:\/\/127\.0\.0\.1:\d+ 200\n$/u);
});

/** Has Node name the system `platform` until the test ends. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the test, which undoes it
function platformed(t: TestContext, platform: string): void {
  const { platform: before } = process;
  Object.defineProperty(process, "platform", { value: platform });
  t.after(() => {
    Object.defineProperty(process, "platform", { value: before });
  });
}

/**
 * On Windows, which munus has no build for, `serve` says so before it looks for a program.
 *
 * Scenario: `serve` on a system that Node names `win32`, `program` naming a script of the client's
 * version.
 *
 * Expected behavior:
 * - it rejects with an `Error`, its words asserted whole, and the script was not run.
 */
test("a system munus is not built for is said", async (t) => {
  platformed(t, "win32");
  const program = script(`touch "$0.served"; echo '${SAYS}'`);

  const words = await said(serve({ program }));

  assert.equal(words, "Error: munus has no build for Windows: `serve` runs on Linux and macOS");
  assert.equal(wasServed(program), false);
});
