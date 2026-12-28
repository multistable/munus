// SPDX-License-Identifier: Apache-2.0
/**
 * The test helper, `serve`: it starts the program a caller names, or the one `MUNUS_BIN` names, in
 * development, answers once it is ready, and stops it; a program it cannot use is said, naming
 * nothing of what the program printed.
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

  // Its own process group, which the program it starts joins, so that whatever the assertions
  // find, the test ends all it started.
  const ran = spawn(process.execPath, ["--input-type=module", "--eval", script], {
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
 * A program the helper cannot use is said, naming the program and what to set, nothing of what it
 * printed, and leaving no folder: none named; one that does not exist; one that ends before it is
 * ready; and one whose first line is not `server.ready`.
 *
 * Scenario: `serve`, `TMPDIR` naming a fresh folder, with an empty program; with a path where no
 * program is; with a script that ends with code 3; with `false`, which ends at once with code 1;
 * and with `echo`, which prints its arguments, `serve --port 0`.
 *
 * Expected behavior:
 * - the first rejects naming `program` and `MUNUS_BIN`;
 * - the second rejects naming the path, the system's code `ENOENT` and what to set;
 * - the third and the fourth say the program ended with its code before it was ready, naming it;
 * - the last says the program did not say `server.ready` on its first line, and not what the line
 *   held;
 * - the fresh folder is empty after each.
 */
test("a program the helper cannot use is said, naming nothing it printed", async () => {
  const folder = await fresh();
  const scripts = await fresh();
  const three = join(scripts, "ends-with-3");
  await writeFile(three, "#!/bin/sh\nexit 3\n", { mode: 0o755 });
  const missing = join(scripts, "no-such-program");
  const said = async (program: string): Promise<string> => {
    const answered = await within(folder, async () => {
      try {
        await serve({ program });
        return "served";
      } catch (error) {
        return error instanceof Error ? error.message : String(error);
      }
    });
    return answered;
  };

  const words = [
    await said(""),
    await said(missing),
    await said(three),
    await said("/usr/bin/false"),
    await said("/bin/echo"),
  ];

  const [none, absent, ended, falsy, echoed] = words;
  assert.match(none ?? "", /`program`, or set `MUNUS_BIN`/u);
  assert.ok((absent ?? "").includes(missing) && (absent ?? "").includes("ENOENT"), absent);
  assert.match(absent ?? "", /`program`.*`MUNUS_BIN`/u);
  assert.ok((ended ?? "").includes(three), ended);
  assert.match(ended ?? "", /ended with code 3 before it said it was ready/u);
  assert.match(falsy ?? "", /ended with code 1 before it said it was ready/u);
  assert.match(echoed ?? "", /did not say `server.ready`.*on its first line/u);
  assert.ok(!(echoed ?? "").includes("--port"));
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
