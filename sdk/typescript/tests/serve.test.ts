// SPDX-License-Identifier: Apache-2.0
/**
 * The test helper, `serve`: it starts the program a caller names, or the one `MUNUS_BIN` names, in
 * development, answers once it is ready, and stops it; a program it cannot use is said, with nothing
 * left of it.
 */

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { setTimeout } from "node:timers/promises";

import { serve } from "../src/serve.ts";
import { SAYS, STAMPED, said } from "./programs.ts";
import { OWN } from "./stamped.ts";

/** The program the stage names, which the suite runs. */
const PROGRAM = process.env["MUNUS_BIN"] ?? "";

/**
 * A server the helper started answers a client's call, and once stopped answers none.
 *
 * Scenario: `serve` with the program given by its option; ana registers her seat, and reads it;
 * the server is stopped; a client of it made before reads the seat again.
 *
 * Expected behavior:
 * - the server's `api` and `a2a` are URLs on 127.0.0.1, and its token is not empty;
 * - ana's read shows her seat;
 * - after the stop, the read fails `Unreachable`: nothing serves the port.
 */
test("a server the helper started answers, and once stopped answers nothing", async () => {
  const served = await serve({ program: PROGRAM });
  const ana = served.client("ana", { deadline: 200, pause: 10, longest: 10 });
  let stopped = false;
  try {
    await ana.register("agent/ana");
    const seen = await ana.read("agent/ana", { seat: "agent/ana" });
    assert.match(served.api, /^http:\/\/127\.0\.0\.1:\d+$/u);
    assert.match(served.a2a, /^http:\/\/127\.0\.0\.1:\d+$/u);
    assert.notEqual(served.token, "");
    assert.ok(seen.seat !== undefined);
    await served.stop();
    stopped = true;
    await assert.rejects(ana.read("agent/ana", { seat: "agent/ana" }), { name: "Unreachable" });
  } finally {
    if (!stopped) {
      await served.stop();
    }
  }
});

/**
 * A server whose clock the helper holds moves only when a test moves it.
 *
 * Scenario: `serve` with `held`, the program from `MUNUS_BIN`; the clock moved to where it is,
 * then a minute on.
 *
 * Expected behavior:
 * - the second move answers the first's time and sixty seconds.
 */
test("a held clock moves only when a test moves it", async () => {
  const served = await serve({ held: true });
  try {
    const now = await served.moved(0);
    const later = await served.moved(now + 60);

    assert.equal(later, now + 60);
  } finally {
    await served.stop();
  }
});

/** A fresh folder, which `serve` makes its own folder in while `TMPDIR` names it. */
async function fresh(): Promise<string> {
  const made = await mkdtemp(join(tmpdir(), "serve-test-"));
  folders.push(made);
  return made;
}

/** The folders the tests made, each removed once the file's tests end. */
const folders: string[] = [];

after(async () => {
  await Promise.all(folders.map((folder) => rm(folder, { recursive: true, force: true })));
});

/** What `run` does with `TMPDIR` naming `folder`, which `serve` makes its folder in. */
async function within<T>(folder: string, run: () => Promise<T>): Promise<T> {
  const before = process.env["TMPDIR"];
  process.env["TMPDIR"] = folder;
  try {
    return await run();
  } finally {
    if (before === undefined) {
      delete process.env["TMPDIR"];
    } else {
      process.env["TMPDIR"] = before;
    }
  }
}

/** Whether a server answers at `url` within a second: a stopped one never does. */
async function answers(url: string): Promise<boolean> {
  try {
    await fetch(url, { signal: AbortSignal.timeout(1000) });
    return true;
  } catch {
    return false;
  }
}

/**
 * `stop()` leaves no program and no folder.
 *
 * Scenario: `serve` while `TMPDIR` names a fresh folder; the server is stopped.
 *
 * Expected behavior:
 * - before the stop, the server answers and its folder is in the fresh one;
 * - after it, the server answers nothing, and the fresh folder is empty.
 */
test("stop leaves no program and no folder", async () => {
  const folder = await fresh();
  const served = await within(folder, serve);

  const running = [await answers(served.api), (await readdir(folder)).length];
  await served.stop();

  assert.deepEqual(running, [true, 1]);
  assert.equal(await answers(served.api), false);
  assert.deepEqual(await readdir(folder), []);
});

/**
 * Ends every process of the group `leader` leads, where any is left; none left is no fault, nor a
 * group whose last member is exiting, which macOS may answer `EPERM`.
 */
function killedGroup(leader: number | undefined): void {
  if (leader === undefined) {
    return;
  }
  try {
    process.kill(-leader, "SIGKILL");
  } catch (error) {
    if (!(
      error instanceof Error &&
      "code" in error &&
      ["ESRCH", "EPERM"].includes(String(error.code))
    )) {
      throw error;
    }
  }
}

/**
 * A process that starts the helper and ends normally, never calling `stop()`, ends with it the
 * program it started, and removes its folder: once ready, the helper keeps no process open.
 *
 * Scenario: a Node process, `TMPDIR` naming a fresh folder, starts `serve`, prints the server's
 * URL, and ends its script there.
 *
 * Expected behavior:
 * - the process ends of itself, with code 0, within 10 s;
 * - after it, the server answers nothing, and the fresh folder is empty.
 */
test("a process that ends normally ends the program it started", async () => {
  const folder = await fresh();
  const helper = new URL("../src/serve.ts", import.meta.url).href;
  const script = `const { serve } = await import(${JSON.stringify(helper)}); const served = await serve(); process.stdout.write(served.api);`;

  // Its own process group, so that whatever the assertions find, the test ends the process; the
  // program it starts leads a group of its own, which that process ends as it exits.
  const ran = spawn(process.execPath, [...STAMPED, "--input-type=module", "--eval", script], {
    env: { ...process.env, TMPDIR: folder },
    stdio: ["ignore", "pipe", "inherit"],
    detached: true,
  });
  try {
    let api = "";
    ran.stdout.setEncoding("utf8");
    ran.stdout.on("data", (chunk: string) => {
      api += chunk;
    });
    const code = await Promise.race([
      once(ran, "close").then((ended: readonly unknown[]) => ended[0]),
      setTimeout(10_000, "still running", { ref: false }),
    ]);

    assert.equal(code, 0);
    assert.match(api, /^http:\/\/127\.0\.0\.1:\d+$/u);
    assert.equal(await answers(api), false);
    assert.deepEqual(await readdir(folder), []);
  } finally {
    killedGroup(ran.pid);
  }
});

/**
 * A program the helper cannot use is said, naming the program, what named it and how it ended, and
 * leaving no folder: one that does not exist; one that ends before it is ready; and two that are no
 * munus, each a script the test writes.
 *
 * Scenario: `serve`, `TMPDIR` naming a fresh folder, with a path where no program is; with a script
 * that says the client's version and ends with code 3; with one that ends at once with code 1; and
 * with one that prints its first argument.
 *
 * Expected behavior:
 * - each rejects with an `Error`, its words asserted whole;
 * - the fresh folder is empty after them.
 */
test("a program the helper cannot use is said and leaves nothing", async () => {
  const folder = await fresh();
  const scripts = await fresh();
  const says = `[ "$1" = --version ] && { echo '${SAYS}'; exit; }`;
  const scripted = async (name: string, does: string): Promise<string> => {
    const path = join(scripts, name);
    await writeFile(path, `#!/bin/sh\n${does}\n`, { mode: 0o755 });
    return path;
  };
  const three = await scripted("ends-with-3", `${says}\nexit 3`);
  const one = await scripted("ends-with-1", "exit 1");
  const prints = await scripted("prints", 'echo "$1"');
  const missing = join(scripts, "no-such-program");
  const words = (program: string): Promise<string> =>
    within(folder, () => said(serve({ program })));

  const each = [await words(missing), await words(three), await words(one), await words(prints)];

  const version = "did not say a version of munus: run with `--version`, it ended with";
  const only = `\`serve\` starts only the munus of the client's own version, ${OWN}`;
  assert.deepEqual(each, [
    `Error: \`program\` names \`${missing}\`, and \`serve\` finds no file there: it is the path of the munus to start`,
    `Error: \`${three}\` (from \`program\`) ended with code 3 before it was ready; it wrote nothing on standard error`,
    `Error: \`${one}\` (from \`program\`) ${version} code 1, having printed nothing; ${only}`,
    `Error: \`${prints}\` (from \`program\`) ${version} code 0, having printed \`--version\`; ${only}`,
  ]);
  assert.deepEqual(await readdir(folder), []);
});

/**
 * A client of the server acts as the principal it is given, with no credential handed over.
 *
 * Scenario: a server where the owner has declared `agent`, open to any principal; ana, her client
 * given a deadline too, sends bo a task, which he takes and answers. A runtime is handed the
 * server's URL and its token, and reads ana's seat as her, over HTTP.
 *
 * Expected behavior:
 * - ana's wait gives bo's answer;
 * - the runtime is answered 200.
 */
test("a test has a client for each of its agents", async () => {
  const served = await serve({ program: PROGRAM });
  try {
    await served.client("owner").rule("agent", { eligible: "any", scope: "key" });
    const [ana, bo] = [served.client("ana", { deadline: 5000 }), served.client("bo")];
    await ana.register("agent/ana");
    await bo.register("agent/bo");
    const sent = await ana.send("agent/ana", "agent/bo", "status?");
    const task = sent.opened[0]?.fact ?? "";
    await bo.take("agent/bo", task);
    await bo.answer("agent/bo", task, "all well");
    const waited = await ana.waitTask("agent/ana", task);
    const read = await fetch(`${served.api}/v1/spaces/dev/reads`, {
      method: "POST",
      headers: {
        authorization: `Bearer ${served.token}`,
        "munus-principal": "ana",
        "content-type": "application/json",
      },
      body: JSON.stringify({ as: { seat: "agent/ana" }, of: { seat: "agent/ana" } }),
    });

    assert.equal(waited.answer?.text, "all well");
    assert.equal(read.status, 200);
  } finally {
    await served.stop();
  }
});
