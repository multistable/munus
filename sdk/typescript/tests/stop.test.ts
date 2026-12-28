// SPDX-License-Identifier: Apache-2.0
/**
 * How a test's munus ends: by `stop`, which ends the program's whole process group, by force where
 * it must, removes the folder and says what it could not do; or by a normal exit of the process
 * that started it.
 */

import assert from "node:assert/strict";
import { chmodSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { serve } from "../src/serve.ts";
import {
  IMPORTS,
  MUNUS,
  READY,
  RUNS_ON,
  STAMPED,
  answers,
  child,
  folderOf,
  kept,
  ran,
  runs,
  said,
  script,
  serving,
  shortened,
} from "./programs.ts";

/** A shell's text that ignores `SIGTERM`, and every process it then starts too. */
const DEAF = "trap '' TERM";

/**
 * A process that starts a server and never stops it ends it, and removes its folder, as it ends
 * normally.
 *
 * Scenario: a Node process starts a server, prints its address, and then exits with 3 by
 * `process.exit`, or throws an error that nothing catches.
 *
 * Expected behavior:
 * - the process ends as it would with no server, with 3 and with 1;
 * - nothing answers at the address, and no folder is left.
 */
test("a process that exits or throws stops its server", async (t) => {
  const made = folderOf(t);
  const env = { MUNUS_BIN: MUNUS, TMPDIR: made };
  const starts = `${IMPORTS} const served = await serve(); console.log(served.api);`;
  const endings = ["process.exit(3);", 'throw new Error("the test\'s own");'];

  const processes = await Promise.all(
    endings.map((ending) => child(`${starts} ${ending}`, made, env, STAMPED)),
  );

  assert.deepEqual(
    processes.map(({ ended }) => ended),
    [3, 1],
  );
  const left = await Promise.all(processes.map(({ out }) => answers(out.trim())));
  assert.deepEqual(left, [false, false]);
  assert.deepEqual(readdirSync(made), []);
});

/** A module's text that exits with 5 once the program has run `times` times and not ended. */
function exits(program: string, times: number): string {
  return `import { existsSync, readFileSync } from "node:fs";
${IMPORTS}
serve({ program: ${JSON.stringify(program)} }).then(() => process.exit(6), () => process.exit(7));
const ran = ${JSON.stringify(`${program}.ran`)};
setInterval(() => {
  if (existsSync(ran) && readFileSync(ran, "utf8").trim().split("\\n").length === ${times}) process.exit(5);
}, 10);`;
}

/**
 * A process that exits while a server starts leaves no process and no folder.
 *
 * Scenario: a program that runs on in silence, as it is run with `--version`, or to serve, ignoring
 * `SIGTERM`; the Node process that started it exits with 5 once it runs.
 *
 * Expected behavior:
 * - the process ends with 5;
 * - the program runs no more, and no folder is left.
 */
test("an exit while a server starts leaves nothing", async (t) => {
  const made = folderOf(t);
  const asked = script(`${DEAF}; ${RUNS_ON}`);
  const started = serving(`${DEAF}; ${RUNS_ON}`);

  const processes = await Promise.all([
    child(exits(asked, 1), made, { TMPDIR: made }, STAMPED),
    child(exits(started, 2), made, { TMPDIR: made }, STAMPED),
  ]);

  assert.deepEqual(
    processes.map(({ ended }) => ended),
    [5, 5],
  );
  assert.deepEqual(
    [await ran(asked), await ran(started)],
    [
      [1, 0],
      [2, 0],
    ],
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A process that exits while a stop waits finishes it.
 *
 * Scenario: a program that ignores `SIGTERM` and says it is ready; a Node process starts it, asks
 * for its stop, and exits with 5 while the stop waits.
 *
 * Expected behavior:
 * - the process ends with 5;
 * - the program runs no more, and no folder is left.
 */
test("a normal exit finishes a stop that still waits", async (t) => {
  const made = folderOf(t);
  const program = serving(`${DEAF}; ${READY}; ${RUNS_ON}`);
  const code = `${IMPORTS} const served = await serve(); served.stop(); setTimeout(() => process.exit(5), 100);`;

  const { ended } = await child(code, made, { MUNUS_BIN: program, TMPDIR: made }, STAMPED);

  assert.equal(ended, 5);
  assert.deepEqual(await ran(program), [2, 0]);
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A stop ends the server and removes the empty folder it ran in; a second does nothing, and the end
 * of an `await using` block is a stop.
 *
 * Scenario: a server stopped twice at once, and once more; then one ended as such a block ends it,
 * by its `Symbol.asyncDispose`, since the oldest Node of the suite reads no `await using`.
 *
 * Expected behavior:
 * - while each serves, it answers, and one folder is there, holding nothing;
 * - after it, nothing answers and no folder is there.
 */
test("a stop leaves no server and no folder however often it is asked", async (t) => {
  const made = folderOf(t);
  const held = (): string[][] => readdirSync(made).map((folder) => readdirSync(join(made, folder)));
  const served = await serve({ program: MUNUS });
  const running = [await answers(served.api), held()];

  await Promise.all([served.stop(), served.stop()]);
  await served.stop();

  const stopped = [await answers(served.api), held()];
  const disposed = await serve({ program: MUNUS });
  running.push(await answers(disposed.api), held());
  await disposed[Symbol.asyncDispose]();
  stopped.push(await answers(disposed.api), held());

  assert.deepEqual(running, [true, [[]], true, [[]]]);
  assert.deepEqual(stopped, [false, [], false, []]);
});

/**
 * Each server has a port and a store of its own, so two run at once, and the helper listens once for
 * the process's exit, however many there are.
 *
 * Scenario: a server started while another serves; the first stopped, then the second.
 *
 * Expected behavior:
 * - both answer, at four addresses, and once the first is stopped the second still does;
 * - one listener of the exit is there while either serves, and none after.
 */
test("two servers run at once", async (t) => {
  folderOf(t);
  const listening = process.listenerCount("exit");
  const [first, second] = [await serve({ program: MUNUS }), await serve({ program: MUNUS })];

  const both = [await answers(first.api), await answers(second.api)];
  const listeners = [process.listenerCount("exit") - listening];
  await first.stop();
  const alone = [await answers(first.api), await answers(second.api)];
  listeners.push(process.listenerCount("exit") - listening);
  await second.stop();
  listeners.push(process.listenerCount("exit") - listening);

  assert.deepEqual(both, [true, true]);
  assert.equal(new Set([first.api, first.a2a, second.api, second.a2a]).size, 4);
  assert.deepEqual(alone, [false, true]);
  assert.deepEqual(listeners, [1, 1, 0]);
});

/**
 * The program runs in the folder made for it, never in the test's own.
 *
 * Scenario: a program that keeps the name of the folder it runs in, and says it is ready.
 *
 * Expected behavior:
 * - it runs in the one folder made, which holds nothing.
 */
test("the server runs in the empty folder made for it", async (t) => {
  const made = folderOf(t);
  const program = serving(`pwd -P > "$0.runs"; ${READY}; ${RUNS_ON}`);

  const served = await serve({ program });
  const folders = readdirSync(made).map((folder) => join(made, folder));
  const found = folders.map((folder) => [realpathSync(folder), readdirSync(folder)]);
  await served.stop();

  assert.deepEqual(found, [[readFileSync(`${program}.runs`, "utf8").trim(), []]]);
});

/**
 * A program that does not end when it is asked to is killed once the longest wait has passed,
 * counted once.
 *
 * Scenario: a program that ignores `SIGTERM` and says it is ready; the longest wait a second and a
 * half.
 *
 * Expected behavior:
 * - the stop takes that long at least, and under twice as long;
 * - the program runs no more, and no folder is left.
 */
test("a program that ignores the stop is killed", async (t) => {
  const made = folderOf(t);
  shortened(t, { ends: 1500 });
  const program = serving(`${DEAF}; ${READY}; ${RUNS_ON}`);
  const served = await serve({ program });

  const began = performance.now();
  await served.stop();
  const took = performance.now() - began;

  assert.ok(took >= 1490 && took < 3000, String(took));
  assert.deepEqual(await ran(program), [2, 0]);
  assert.deepEqual(readdirSync(made), []);
});

/** A program that starts a process which ignores `SIGTERM` and has closed its output, then is ready. */
function withMember(): string {
  const program = serving(
    `/bin/sh "$0.member" "$0" >&- 2>&- &\nwhile [ ! -s "$0.pid" ]; do sleep 0.01; done\n${READY}\n${RUNS_ON}`,
  );
  writeFileSync(`${program}.member`, `${DEAF}; echo $$ > "$1.pid"; ${RUNS_ON}\n`);
  return program;
}

/**
 * A stop leaves no process of the program's group, one that ignores the signal and holds no output
 * among them.
 *
 * Scenario: a program that starts a process which ignores `SIGTERM` and has closed its output, and
 * then says it is ready.
 *
 * Expected behavior:
 * - after the stop, that process runs no more.
 */
test("a stop ends every process of the group", async (t) => {
  folderOf(t);
  const program = withMember();

  const served = await serve({ program });
  const member = await kept(program, "pid");
  await served.stop();

  assert.notEqual(member, 0);
  assert.equal(await runs(member), false);
});

/**
 * A module's text that keeps each signal sent, and prints them and exits with 5 as the folder of a
 * server begins to be removed.
 */
const REMOVING = `import removing from "node:fs/promises";
import { syncBuiltinESMExports } from "node:module";
const [sent, kill] = [[], process.kill];
process.kill = (number, signal) => { sent.push(signal); return kill.call(process, number, signal); };
removing.rm = () => { process.on("exit", () => console.log(sent.join(" "))); process.exit(5); };
syncBuiltinESMExports();`;

/**
 * A process that exits while a stop removes the folder removes it, and signals nothing more: the
 * group was killed by then.
 *
 * Scenario: a program that starts a process which ignores `SIGTERM` and has closed its output, and
 * says it is ready; a Node process starts it and stops it, and exits with 5 as the stop begins to
 * remove the folder.
 *
 * Expected behavior:
 * - the process ends with 5, having sent the group `SIGTERM`, looked for it as the program ended,
 *   sent it `SIGKILL`, and sent it nothing after;
 * - no folder is left.
 */
test("an exit while a stop removes the folder removes it", async (t) => {
  const made = folderOf(t);
  const program = withMember();
  const code = `${REMOVING} ${IMPORTS} const served = await serve(); sent.length = 0; await served.stop();`;

  const env = { MUNUS_BIN: program, TMPDIR: made };
  const { ended, out, error } = await child(code, made, env, STAMPED);

  assert.deepEqual([ended, error], [5, ""]);
  assert.deepEqual(
    out
      .trim()
      .split(" ")
      .filter((signal) => signal !== "0"),
    ["SIGTERM", "SIGKILL"],
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A group with no process left is sent no signal by a stop.
 *
 * Scenario: a program that says it is ready, closes its output, and then fails; it is stopped once
 * a read of its clock has said that it ended.
 *
 * Expected behavior:
 * - the stop sends no signal, and looks for no group.
 */
test("a stop sends nothing to a group that has emptied", async (t) => {
  folderOf(t);
  const served = await serve({
    program: serving(`${READY}; exec >&-; sleep 0.2; exit 4`),
    held: true,
  });
  assert.match(await said(served.now()), /ended with code 4$/u);
  const sent = t.mock.method(process, "kill");

  await served.stop();

  assert.deepEqual(
    sent.mock.calls.map((call) => call.arguments),
    [],
  );
});

/**
 * A group whose program ended before another process of it is looked for again as the output closes,
 * since that one has then most often ended too.
 *
 * Scenario: a program that starts another, which holds its output, says it is ready and ends, and
 * ends before it; the test answers for the system, which finds each group once, and none of it from
 * then on. The program is stopped once a read of its clock has said that it ended.
 *
 * Expected behavior:
 * - the group is looked for twice, and is sent no signal.
 */
test("a group that outlives its program is looked for as its output closes", async (t) => {
  folderOf(t);
  const program = serving(`/bin/sh "$0.member" & exit 0`);
  writeFileSync(`${program}.member`, `sleep 0.3; ${READY}\n`);
  const sent = new Map<number, unknown[]>();
  t.mock.method(process, "kill", (group: number, signal: unknown) => {
    const signals = sent.get(group) ?? [];
    sent.set(group, [...signals, signal]);
    if (signals.length > 0) {
      throw Object.assign(new Error("kill ESRCH"), { code: "ESRCH" });
    }
    return true;
  });

  const served = await serve({ program, held: true });
  assert.match(await said(served.now()), /ended with code 0$/u);
  await served.stop();

  assert.deepEqual([...sent.values()].at(-1), [0, 0]);
});

/** A module's text that starts a process in a session of its own, which holds its output. */
const LEAVES = `const left = require("node:child_process").spawn("sleep", ["60"], { detached: true, stdio: ["ignore", "inherit", "ignore"] });
require("node:fs").writeFileSync(process.argv[1], String(left.pid));
left.unref();`;

/** A shell's text that runs `LEAVES`, the process it leaves kept in the program's file `.left`. */
const LEFT = `"${process.execPath}" -e '${LEAVES}' "$0.left"`;

/** Ends the process that `program` left, where it left one. */
async function endLeft(program: string): Promise<void> {
  const left = await kept(program, "left");
  if (left > 0) {
    process.kill(left, "SIGKILL");
  }
}

/** What a stop says of `program`, whose output is held half a second after it. */
function holds(program: string): string {
  return `\`${program}\` was stopped, and 0.5 seconds later a process still holds its output: \`serve\` ends the process group that the program leads, and no process that left it`;
}

/**
 * A stop that cannot end what the program started, as a process in a session of its own, says so and
 * does not wait for it.
 *
 * Scenario: a program that starts a process in a session of its own, which holds its output, and
 * then says it is ready, and is stopped twice; and one that fails instead, whose end is waited for
 * a second.
 *
 * Expected behavior:
 * - the first `stop`, and `serve` after its refusal, reject with an `Error`, the words asserted
 *   whole;
 * - the program runs no more, no folder is left, and the second stop does nothing.
 */
test("a process that left the group and holds the output is said", async (t) => {
  const made = folderOf(t);
  shortened(t, { ends: 200, dies: 500 });
  const ready = serving(`${LEFT}; ${READY}; ${RUNS_ON}`);
  const never = serving(`${LEFT}; echo no; exit 1`);
  const words: string[] = [];
  try {
    const served = await serve({ program: ready });
    words.push(await said(served.stop()), await said(served.stop()));
    shortened(t, { ends: 1000, dies: 500 });
    words.push(await said(serve({ program: never })));
  } finally {
    await endLeft(ready);
    await endLeft(never);
  }

  assert.deepEqual(words, [
    `Error: ${holds(ready)}`,
    "no error",
    `Error: \`${never}\` (from \`program\`) did not say \`server.ready\` as munus does on its first line, which was \`no\`, and ended with code 1; it wrote nothing on standard error\n${holds(never)}`,
  ]);
  assert.deepEqual(
    [await ran(ready), await ran(never)],
    [
      [2, 0],
      [2, 0],
    ],
  );
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A stop whose signals the system refuses says that the program still runs, and a later one ends it.
 *
 * Scenario: a program that says it is ready; the system refuses each signal to its group, then takes
 * them.
 *
 * Expected behavior:
 * - the first stop rejects with an `Error`, its words asserted whole, and leaves the folder;
 * - after the second, the program runs no more, and no folder is left.
 */
test("a program the system does not end is said and stopped by a later stop", async (t) => {
  const made = folderOf(t);
  shortened(t, { ends: 100, dies: 200 });
  const program = serving(`${READY}; ${RUNS_ON}`);
  const served = await serve({ program });
  const refusing = t.mock.method(process, "kill", () => {
    throw Object.assign(new Error("kill EPERM"), { code: "EPERM" });
  });

  const words = await said(served.stop());
  const left = readdirSync(made).length;
  refusing.mock.restore();
  shortened(t, {});
  await served.stop();

  assert.equal(
    words,
    `Error: \`${program}\` still runs 0.2 seconds after \`serve\` asked the system to kill its process group`,
  );
  assert.equal(left, 1);
  assert.deepEqual(await ran(program), [2, 0]);
  assert.deepEqual(readdirSync(made), []);
});

/**
 * A stop whose folder was removed before it ends the server and rejects nothing.
 *
 * Scenario: a server whose folder the test removes, stopped twice.
 *
 * Expected behavior:
 * - neither stop rejects, and after them nothing answers.
 */
test("a stop takes a folder that is gone as removed", async (t) => {
  const made = folderOf(t);
  const served = await serve({ program: MUNUS });
  rmSync(made, { recursive: true });

  const words = [await said(served.stop()), await said(served.stop())];

  assert.deepEqual(words, ["no error", "no error"]);
  assert.equal(await answers(served.api), false);
});

/**
 * A folder that is still there after a stop is never passed over in silence.
 *
 * Scenario: a server stopped where the folder above its own may not be changed.
 *
 * Expected behavior:
 * - the stop rejects with the system's error, `EACCES`, and nothing answers.
 */
test("a folder that a stop cannot remove is said", async (t) => {
  const made = folderOf(t);
  const served = await serve({ program: MUNUS });
  chmodSync(made, 0o500);
  t.after(() => {
    chmodSync(made, 0o700);
  });

  const words = await said(served.stop());

  assert.match(words, /^Error: EACCES: permission denied/u);
  assert.equal(await answers(served.api), false);
});

/**
 * A launcher that runs munus beside it, and passes no signal on, ends with that munus.
 *
 * Scenario: `program` names a script that runs munus and waits for it, as npm's launcher does.
 *
 * Expected behavior:
 * - the server answers;
 * - after the stop, nothing answers, and the log's last line is munus's stop.
 */
test("a launcher ends with the munus it runs", async (t) => {
  folderOf(t);
  const launches = `"${MUNUS}" "$@"\nexit $?`;
  const served = await serve({ program: script(launches, launches) });

  const running = await answers(served.api);
  await served.stop();

  assert.equal(running, true);
  assert.equal(await answers(served.api), false);
  assert.equal(served.log.at(-1)?.["event"], "server.stopped");
});

/**
 * A server whose log fills more than a pipe holds stops as one whose log is read: with 0.
 *
 * Scenario: `program` names a script that runs munus and keeps the code it ended with; the owner
 * declares 400 roles, each a line of the log, and the server is stopped.
 *
 * Expected behavior:
 * - munus ended with 0, which it does only where its last lines were written.
 */
test("a log that the test never reads does not hold the stop", async (t) => {
  folderOf(t);
  const program = script(
    `"${MUNUS}" "$@"`,
    `trap : TERM\n"${MUNUS}" "$@"\ncode=$?\necho $code > "$0.code"\nexit $code`,
  );
  const served = await serve({ program });
  const owner = served.client("owner");
  const roles = Array.from({ length: 400 }, (_, index) => `role-${index}`);

  await Promise.all(roles.map((role) => owner.rule(role, { eligible: "any", scope: "key" })));
  await served.stop();

  assert.equal(readFileSync(`${program}.code`, "utf8"), "0\n");
});

/**
 * A munus that ends after its launcher is given the time to end by itself, as its log says.
 *
 * Scenario: a program that runs another beside it and ends at once when it is asked to; the other
 * says that it is ready and, asked to end, says three tenths of a second later that it stopped.
 *
 * Expected behavior:
 * - the log's last line is `server.stopped`.
 */
test("a munus whose launcher ended first says its last lines", async (t) => {
  folderOf(t);
  const program = serving(`trap 'exit 0' TERM; /bin/sh "$0.munus" & wait`);
  writeFileSync(
    `${program}.munus`,
    `trap 'sleep 0.3; echo "{\\"event\\":\\"server.stopped\\"}"; exit 0' TERM\n${READY}\nwhile :; do sleep 0.01; done\n`,
  );

  const served = await serve({ program });
  await served.stop();

  assert.deepEqual(served.log.at(-1), { event: "server.stopped" });
});
