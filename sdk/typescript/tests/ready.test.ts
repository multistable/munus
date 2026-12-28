// SPDX-License-Identifier: Apache-2.0
/**
 * A program of the client's version that is not ready as munus is: `serve` says how it ended, its
 * first line and its last lines on standard error, but for a line that names a token or holds the
 * server's, and leaves no process and no folder.
 */

import assert from "node:assert/strict";
import { chmodSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { serve } from "../src/serve.ts";
import {
  NOWHERE,
  READY,
  RUNS_ON,
  SAYS,
  WROTE,
  folderOf,
  ran,
  said,
  script,
  serving,
  shortened,
} from "./programs.ts";
import { OWN } from "./stamped.ts";

/** The start's refusal of a munus that does not take one of its options. */
const REFUSES = '{"ok":false,"command":"serve","error":{"code":"usage","reason":"unknown_option"}}';

/** What an error says where a program wrote nothing on standard error. */
const SILENT = "it wrote nothing on standard error";

/** What an error says before the last lines a program wrote on standard error. */
const LAST = "its last lines on standard error:\n";

/** Each program that ends by itself before it is ready: what it does, and how that is said. */
const ENDS: readonly (readonly [string, string])[] = [
  [
    "for i in 1 2 3 4 5 6; do echo line $i >&2; done; exit 3",
    `ended with code 3 before it was ready; ${LAST}line 2\nline 3\nline 4\nline 5\nline 6`,
  ],
  ["exit 1", `ended with code 1 before it was ready; ${SILENT}`],
  ["kill -11 $$", `was ended by signal 11 before it was ready; ${SILENT}`],
  [
    `echo '{"event":"other"}'; sleep 0.2; echo why >&2; exit 3`,
    `did not say \`server.ready\` as munus does on its first line, which was \`{"event":"other"}\`, and ended with code 3; ${LAST}why`,
  ],
  [
    `echo '${REFUSES}'; exit 5`,
    `did not say \`server.ready\` as munus does on its first line, which was \`${REFUSES}\`, and ended with code 5; ${SILENT}`,
  ],
  [
    "echo; kill -9 $$",
    `did not say \`server.ready\` as munus does on its first line, which was blank, and was ended by signal 9; ${SILENT}`,
  ],
];

/** Each program that is not ready and runs on. */
const ON: readonly (readonly [string, string])[] = [
  [
    `echo '{"event":"other"}'; echo why >&2; ${WROTE}; ${RUNS_ON}`,
    `did not say \`server.ready\` as munus does on its first line, which was \`{"event":"other"}\`; ${LAST}why`,
  ],
  [
    `printf 'x%.0s' $(seq 300); echo; ${WROTE}; ${RUNS_ON}`,
    `did not say \`server.ready\` as munus does on its first line, which was \`${"x".repeat(200)}\`; ${SILENT}`,
  ],
  [
    `echo '{"event":"server.ready","api":"http://127.0.0.1:1","a2a":9}'; ${WROTE}; ${RUNS_ON}`,
    `said \`server.ready\` and gave no text for \`a2a\` and \`token\`; ${SILENT}`,
  ],
  [
    `${WROTE}; ${RUNS_ON}`,
    `had not said \`server.ready\` after 0.3 seconds, having printed nothing on standard output; ${SILENT}`,
  ],
  [
    `echo why >&2; printf half; ${WROTE}; ${RUNS_ON}`,
    `had not said \`server.ready\` after 0.3 seconds, having printed \`half\` on standard output; ${LAST}why`,
  ],
  [
    `echo shut >&2; exec >&-; ${WROTE}; ${RUNS_ON}`,
    `closed its standard output before it was ready; ${LAST}shut`,
  ],
];

/**
 * A program that ends before it is ready is said by how it ended, by its first line, and by the last
 * lines it wrote on standard error; and it leaves no process and no folder.
 *
 * Scenario: a program that says the client's version and, run to serve, fails with six lines on
 * standard error, fails in silence, or crashes; says another event, then writes why and fails;
 * refuses its start as munus does; or says a blank line and is killed.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole, five lines of standard error at most;
 * - the program was run twice and runs no more, and no folder is left.
 */
test("a program that ends before it is ready is said and leaves nothing", async (t) => {
  const made = folderOf(t);
  const programs = ENDS.map(([does]) => serving(does));

  const words = await Promise.all(programs.map((program) => said(serve({ program }))));

  assert.deepEqual(
    words,
    ENDS.map(([, how], index) => `Error: \`${programs[index]}\` (from \`program\`) ${how}`),
  );
  assert.deepEqual(
    await Promise.all(programs.map((program) => ran(program))),
    programs.map(() => [2, 0]),
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A program that is not ready and runs on is said by its first line and its last lines on standard
 * error, and is ended.
 *
 * Scenario: a program that says another event, or a line of 300 characters; says it is ready with no
 * token; says nothing, or half a line; or closes its output. Each is waited for once it wrote all it
 * does: three tenths of a second for its first line, and a tenth of one for its end.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole;
 * - the program runs no more, and no folder is left.
 */
test("a program that is never ready is said and ended", async (t) => {
  const made = folderOf(t);
  const programs = ON.map(([does]) => serving(does));

  const words: string[] = [];
  for (const program of programs) {
    shortened(t, { ready: 300, ends: 100 }, program);
    // oxlint-disable-next-line no-await-in-loop -- each is waited for by the one wait
    words.push(await said(serve({ program })));
  }

  assert.deepEqual(
    words,
    ON.map(([, how], index) => `Error: \`${programs[index]}\` (from \`program\`) ${how}`),
  );
  assert.deepEqual(
    await Promise.all(programs.map((program) => ran(program))),
    programs.map(() => [2, 0]),
  );
  assert.deepEqual(readdirSync(made), []);
});

/** What munus says once it is ready, its token among it, and what an error says in its place. */
const SECRET = '{"event":"server.ready","api":"http://127.0.0.1:1","token":"SECRET"';
const UNSAID = "(a line that names `server.ready`, not repeated as it may hold the token)";

/**
 * No error repeats a line that names `server.ready`, which may hold the server's token, however the
 * program came to say it.
 *
 * Scenario: a program that says the ready line with text before it; the line on standard error; the
 * line for `--version`; or half of it, and runs on, waited for three tenths of a second.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole, with no token in them.
 */
test("a line that may hold the token is not repeated", async (t) => {
  folderOf(t);
  const half = serving(`printf '%s' '${SECRET},"a2a":'; ${WROTE}; ${RUNS_ON}`);
  const after = serving(`echo 'note ${SECRET}}'; exit 3`);
  const notes = serving(`echo before >&2; echo '${SECRET}}' >&2; exit 3`);
  const version = script(`echo '${SECRET}}'`, "exit 1");

  const words = [
    await said(serve({ program: after })),
    await said(serve({ program: notes })),
    await said(serve({ program: version })),
  ];
  shortened(t, { ready: 300 }, half);
  words.push(await said(serve({ program: half })));

  assert.deepEqual(words, [
    `Error: \`${after}\` (from \`program\`) did not say \`server.ready\` as munus does on its first line, which was ${UNSAID}, and ended with code 3; ${SILENT}`,
    `Error: \`${notes}\` (from \`program\`) ended with code 3 before it was ready; ${LAST}before\n${UNSAID}`,
    `Error: \`${version}\` (from \`program\`) did not say a version of munus: run with \`--version\`, it ended with code 0, having printed ${UNSAID}; \`serve\` starts only the munus of the client's own version, ${OWN}`,
    `Error: \`${half}\` (from \`program\`) had not said \`server.ready\` after 0.3 seconds, having printed ${UNSAID} on standard output; ${SILENT}`,
  ]);
  assert.ok(!words.join("\n").includes("SECRET"));
});

/**
 * No error repeats a line that names `token`, in any case, nor one that holds the token that the
 * program gave, as munus's own form for people and a launcher may write it.
 *
 * Scenario: a program that says a token on standard error, one that says it on its first line, and
 * one whose ready line gives a token and no `a2a`, and which then writes that token alone, among
 * other lines; each fails with 3.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole, with no token in them.
 */
test("a line that names a token or holds the server's is not repeated", async (t) => {
  folderOf(t);
  const programs = [
    serving("echo before >&2; echo '  Token: MADE-UP' >&2; exit 3"),
    serving("echo 'token: MADE-UP'; exit 3"),
    serving(
      `echo '{"event":"server.ready","api":"${NOWHERE}","token":"MADE-UP"}'; echo before >&2; echo 'given MADE-UP' >&2; ${WROTE}; ${RUNS_ON}`,
    ),
  ];

  const words: string[] = [];
  for (const program of programs) {
    shortened(t, {}, program === programs[2] ? program : undefined);
    // oxlint-disable-next-line no-await-in-loop -- the last is waited for by the one wait
    words.push(await said(serve({ program })));
  }

  const untold = "(a line that names `token`, not repeated as it may hold the token)";
  assert.deepEqual(words, [
    `Error: \`${programs[0]}\` (from \`program\`) ended with code 3 before it was ready; ${LAST}before\n${untold}`,
    `Error: \`${programs[1]}\` (from \`program\`) did not say \`server.ready\` as munus does on its first line, which was ${untold}, and ended with code 3; ${SILENT}`,
    `Error: \`${programs[2]}\` (from \`program\`) said \`server.ready\` and gave no text for \`a2a\`; ${LAST}before\n${untold}`,
  ]);
  assert.ok(!words.join("\n").includes("MADE-UP"));
});

/**
 * A program that is not ready leaves none of the files its prints were written to open.
 *
 * Scenario: a program that fails, started once, and then five times more.
 *
 * Expected behavior:
 * - this process holds no more files open after the five than before them.
 */
test("a program that is not ready leaves no file open", async (t) => {
  folderOf(t);
  const program = serving("exit 1");
  await said(serve({ program }));
  const before = readdirSync("/dev/fd").length;

  for (let start = 0; start < 5; start += 1) {
    // oxlint-disable-next-line no-await-in-loop -- one after another, so that no two are open at once
    await said(serve({ program }));
  }

  assert.ok(readdirSync("/dev/fd").length <= before);
});

/**
 * A program that is not ready is said in full where it removed the folder it ran in.
 *
 * Scenario: a program that removes its folder, says another line, writes why and fails with 3.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole: the first line, the code, and why.
 */
test("a program that removed its folder is still said", async (t) => {
  const made = folderOf(t);
  const program = serving('rmdir "$PWD"; echo gone; echo why >&2; exit 3');

  const words = await said(serve({ program }));

  assert.equal(
    words,
    `Error: \`${program}\` (from \`program\`) did not say \`server.ready\` as munus does on its first line, which was \`gone\`, and ended with code 3; ${LAST}why`,
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A program that is not ready is said in full where its folder cannot be removed, and so is that.
 *
 * Scenario: a program that takes from the folder above its own the right to change it, writes why
 * and fails with 3.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, which gives the code, why, and the system's error for the
 *   folder, naming it.
 */
test("a program whose folder cannot be removed is still said", async (t) => {
  const made = folderOf(t);
  t.after(() => {
    chmodSync(made, 0o700);
  });
  const program = serving('chmod 500 "$PWD/.."; echo why >&2; exit 3');

  const words = await said(serve({ program }));

  const [left = ""] = readdirSync(made);
  const [how, why, unremoved = "", ...more] = words.split("\n");
  assert.equal(
    how,
    `Error: \`${program}\` (from \`program\`) ended with code 3 before it was ready; its last lines on standard error:`,
  );
  assert.equal(why, "why");
  assert.match(unremoved, /^EACCES: permission denied/u);
  assert.ok(unremoved.endsWith(`'${join(made, left)}'`), unremoved);
  assert.deepEqual(more, []);
});

/**
 * A program whose first line grows past what a ready line could be is refused with no wait for the
 * line's end: once the program has ended, or the wait for its end has passed.
 *
 * Scenario: a program that prints 70,000 characters with no end of line, and runs on; the wait for
 * its end is a tenth of a second, and that for its first line the helper's own, a minute.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole;
 * - the program runs no more, and no folder is left.
 */
test("a first line with no end is refused at its bound", async (t) => {
  const made = folderOf(t);
  shortened(t, { ends: 100 });
  const program = serving(`head -c 70000 /dev/zero | tr '\\0' x; ${RUNS_ON}`);

  const words = await said(serve({ program }));

  assert.equal(
    words,
    `Error: \`${program}\` (from \`program\`) did not say \`server.ready\` as munus does on its first line, which was \`${"x".repeat(200)}\`; ${SILENT}`,
  );
  assert.deepEqual(await ran(program), [2, 0]);
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A program that says it is ready, and closes its output before the end of that line, is not ready.
 *
 * Scenario: a program that prints a whole `server.ready` but for its end of line, and ends with 0.
 *
 * Expected behavior:
 * - `serve` rejects with an `Error`, its words asserted whole, which hold no token;
 * - no folder is left.
 */
test("a ready line that was cut short is refused", async (t) => {
  const made = folderOf(t);
  const program = script(`echo '${SAYS}'`, READY.replace("echo", "printf %s"));

  const words = await said(serve({ program }));

  assert.equal(
    words,
    `Error: \`${program}\` (from \`program\`) did not say \`server.ready\` as munus does on its first line, which was ${UNSAID}, and ended with code 0; ${SILENT}`,
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * Settings larger than the system hands to a program are the system's own error, and leave nothing.
 *
 * Scenario: a limit whose value is four million characters.
 *
 * Expected behavior:
 * - `serve` rejects with the system's error, `E2BIG`;
 * - the program was run for its version alone, and no folder is left.
 */
test("settings too large for the system are its own error", async (t) => {
  const made = folderOf(t);
  const program = serving("exit 1");

  const words = await said(serve({ program, limits: { burst: "2".repeat(4_000_000) } }));

  assert.equal(words, "Error: spawn E2BIG");
  assert.deepEqual(await ran(program), [1, 0]);
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A program that is gone by the time it is run to serve is the system's own error, and leaves
 * nothing.
 *
 * Scenario: a program that says the client's version and removes itself.
 *
 * Expected behavior:
 * - `serve` rejects with the system's error, `ENOENT`, naming the program, and no folder is left.
 */
test("a program gone once it said its version is the system's error", async (t) => {
  const made = folderOf(t);
  const program = script(`rm "$0"; echo '${SAYS}'`);

  const words = await said(serve({ program }));

  assert.equal(words, `Error: spawn ${program} ENOENT`);
  assert.deepEqual(readdirSync(made), []);
});
