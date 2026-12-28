// SPDX-License-Identifier: Apache-2.0
/**
 * The README's first screen is `tests/consumer/readme.ts`, its test of a limit
 * `tests/consumer/limits.ts`, and its notice to a group `tests/consumer/group.ts`, which the package's check compiles as consumers of the packed
 * package, and this file runs as a consumer writes them; its door is `tests/consumer/door.ts`,
 * which the check compiles too, and `came.test.ts` runs.
 */

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** The member's folder. */
const MEMBER = join(import.meta.dirname, "..");

/** The first screen's file, from the member. */
const SCREEN = "tests/consumer/readme.ts";

/** The door's file, from the member. */
const DOOR = "tests/consumer/door.ts";

/** The notice to a group's file, from the member. */
const GROUP = "tests/consumer/group.ts";

/** The test of a limit's file, from the member. */
const LIMITS = "tests/consumer/limits.ts";

/** The code block of the README between the marker naming `file` and the next `<!-- end -->`. */
function shown(readme: string, file: string): string | undefined {
  const block = new RegExp(
    `<!-- ${file.replaceAll(".", "\\.")} -->\\n\\n\`\`\`ts\\n(?<code>[\\s\\S]*?)\`\`\`\\n\\n<!-- end -->`,
    "u",
  );
  return block.exec(readme)?.groups?.["code"];
}

/** Ends every process of the group `leader` leads, where any is left; none left is no fault. */
function killedGroup(leader: number | undefined): void {
  if (leader === undefined) {
    return;
  }
  try {
    process.kill(-leader, "SIGKILL");
  } catch (error) {
    if (!(error instanceof Error && "code" in error && error.code === "ESRCH")) {
      throw error;
    }
  }
}

/**
 * Runs `file` as a consumer writes it, the package's name resolved to its sources, in a process
 * group of its own, ended whatever it finds: answers the code it ended with, and what it printed.
 * The program it starts leads a group of its own, which the process ends as it exits.
 */
async function ran(file: string): Promise<[unknown, string]> {
  const running = spawn(process.execPath, ["--import", "./tests/resolving.ts", file], {
    cwd: MEMBER,
    stdio: ["ignore", "pipe", "pipe"],
    detached: true,
  });
  try {
    let said = "";
    running.stdout.setEncoding("utf8");
    running.stderr.setEncoding("utf8");
    running.stdout.on("data", (chunk: string) => {
      said += chunk;
    });
    running.stderr.on("data", (chunk: string) => {
      said += chunk;
    });
    const ended = await once(running, "close").then((args: readonly unknown[]) => args[0]);
    return [ended, said];
  } finally {
    killedGroup(running.pid);
  }
}

/**
 * The README shows the first screen's file whole, its licence line aside.
 *
 * Scenario: the README's block between the marker naming `tests/consumer/readme.ts` and the next
 * `<!-- end -->`, and that file.
 *
 * Expected behavior:
 * - the block is the file, but for its first line, its licence's.
 */
test("the readme shows its first screen's file whole", () => {
  const readme = readFileSync(join(MEMBER, "README.md"), "utf8");
  const file = readFileSync(join(MEMBER, SCREEN), "utf8");

  assert.equal(shown(readme, SCREEN), file.slice(file.indexOf("\n") + 1));
});

/**
 * The README shows its door's file whole, its licence line aside.
 *
 * Scenario: the README's block between the marker naming `tests/consumer/door.ts` and the next
 * `<!-- end -->`, and that file.
 *
 * Expected behavior:
 * - the block is the file, but for its first line, its licence's.
 */
test("the readme shows its door's file whole", () => {
  const readme = readFileSync(join(MEMBER, "README.md"), "utf8");
  const file = readFileSync(join(MEMBER, DOOR), "utf8");

  assert.equal(shown(readme, DOOR), file.slice(file.indexOf("\n") + 1));
});

/**
 * The README's first screen runs as a consumer writes it, against `munus serve`.
 *
 * Scenario: Node runs `tests/consumer/readme.ts`, the package's name resolved to its sources, in a
 * process group of its own, ended whatever the test finds.
 *
 * Expected behavior:
 * - the process ends with code 0: its test passed, and it stopped its server.
 */
test("the readme's first screen runs", async () => {
  const [ended, said] = await ran(SCREEN);

  assert.equal(ended, 0, said);
});

/**
 * The README shows its test of a limit's file whole, its licence line aside.
 *
 * Scenario: the README's block between the marker naming `tests/consumer/limits.ts` and the next
 * `<!-- end -->`, and that file.
 *
 * Expected behavior:
 * - the block is the file, but for its first line, its licence's.
 */
test("the readme shows its test of a limit's file whole", () => {
  const readme = readFileSync(join(MEMBER, "README.md"), "utf8");
  const file = readFileSync(join(MEMBER, LIMITS), "utf8");

  assert.equal(shown(readme, LIMITS), file.slice(file.indexOf("\n") + 1));
});

/**
 * The README's test of a limit runs as a consumer writes it, against `munus serve`.
 *
 * Scenario: Node runs `tests/consumer/limits.ts`, the package's name resolved to its sources, in a
 * process group of its own, ended whatever the test finds.
 *
 * Expected behavior:
 * - the process ends with code 0: its test passed, and it stopped its server.
 */
test("the readme's test of a limit runs", async () => {
  const [ended, said] = await ran(LIMITS);

  assert.equal(ended, 0, said);
});

/**
 * The README shows its notice to a group's file whole, its licence line aside.
 *
 * Scenario: the README's block between the marker naming `tests/consumer/group.ts` and the next
 * `<!-- end -->`, and that file.
 *
 * Expected behavior:
 * - the block is the file, but for its first line, its licence's.
 */
test("the readme shows its notice to a group's file whole", () => {
  const readme = readFileSync(join(MEMBER, "README.md"), "utf8");
  const file = readFileSync(join(MEMBER, GROUP), "utf8");

  assert.equal(shown(readme, GROUP), file.slice(file.indexOf("\n") + 1));
});

/**
 * The README's notice to a group runs as a consumer writes it, against `munus serve`.
 *
 * Scenario: Node runs `tests/consumer/group.ts`, the package's name resolved to its sources, in a
 * process group of its own, ended whatever the test finds.
 *
 * Expected behavior:
 * - the process ends with code 0: its test passed, and it stopped its server.
 */
test("the readme's notice to a group runs", async () => {
  const [ended, said] = await ran(GROUP);

  assert.equal(ended, 0, said);
});

/**
 * The README installs each package of ours by a dist-tag or a version, never by its bare name nor
 * by `latest` or `placeholder`: npm gives a bare name its `latest`, which names the placeholder
 * until a release without a pre-release part, and a pre-release publishes under its own dist-tag.
 *
 * Scenario: every `npm install` line of the README, and the packages of the scope it names.
 *
 * Expected behavior:
 * - it names at least one;
 * - none of them is the bare name, or names the tag `latest` or `placeholder`.
 */
test("the readme installs no package of ours by its bare name", () => {
  const readme = readFileSync(join(MEMBER, "README.md"), "utf8");
  const installed = readme
    .split("\n")
    .filter((line) => line.startsWith("npm install "))
    .flatMap((line) => line.split(" ").filter((word) => word.startsWith("@munus/")));

  assert.notDeepEqual(installed, []);
  assert.deepEqual(
    installed.filter(
      (name) => !/^@munus\/[a-z0-9-]+@\S+$/u.test(name) || /@(?:latest|placeholder)$/u.test(name),
    ),
    [],
  );
});
