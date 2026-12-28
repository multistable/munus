// SPDX-License-Identifier: Apache-2.0
/**
 * The log of a test's munus, `Served.log`: each line as the server wrote it but for the token,
 * whole however it came, and nothing kept of a program that is no munus.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { Printed } from "../src/printed.ts";
import { serve } from "../src/serve.ts";
import { MUNUS, NOWHERE, READY, RUNS_ON, folderOf, kept, serving } from "./programs.ts";

/** The role `agent`, open to any principal, as the setting `charter.roles` takes it. */
const AGENT = { name: "agent", match: "exact", lease: "none", scope: "key", eligible: "any" };

/** The first line of the log of a program that says no more than munus's first. */
const FIRST = { event: "server.ready", api: NOWHERE, a2a: NOWHERE };

/**
 * The log's lines are given in their order, each parsed, the first of them `server.ready` with every
 * field but its token; once the server has stopped, all of them are there.
 *
 * Scenario: a server where ana sends bo a task, which he takes and answers; its log read the moment
 * `serve` answers, and again after its stop.
 *
 * Expected behavior:
 * - as it serves, the first line is `server.ready`, holding the server's address and no `token`;
 * - after the stop, the lines from ana's send on are the send, the take, the answer, the plane's
 *   end, the task's ending and the server's stop, each revision one past the last;
 * - no line holds the token.
 */
test("the log says what happened and never the token", async (t) => {
  folderOf(t);
  const served = await serve({ program: MUNUS, roles: [AGENT] });
  const serves = served.log;
  const [ana, bo] = [served.client("ana"), served.client("bo")];
  await ana.register("agent/ana");
  await bo.register("agent/bo");
  const sent = await ana.send("agent/ana", "agent/bo", "status?");
  const task = sent.opened[0]?.fact ?? "";
  await bo.take("agent/bo", task);
  await bo.answer("agent/bo", task, "all well");
  await ana.waitTask("agent/ana", task);
  await served.stop();

  const [ready] = serves;
  assert.deepEqual(
    [ready?.["event"], ready?.["api"], ready?.["a2a"]],
    ["server.ready", served.api, served.a2a],
  );
  assert.ok(ready !== undefined && !("token" in ready));
  const { log } = served;
  assert.ok(!JSON.stringify([serves, log]).includes(served.token));
  const told = log.slice(log.findIndex((line) => line["act"] === "send"));
  assert.deepEqual(
    told.map((line) => [line["event"], line["act"] ?? line["ending"] ?? line["why"]]),
    [
      ["act.landed", "send"],
      ["act.landed", "take"],
      ["act.landed", "answer"],
      ["act.landed", "end"],
      ["task.ended", "completed"],
      ["server.stopped", "terminated"],
    ],
  );
  const revisions = told.slice(0, 4).map((line) => Number(line["revision"]));
  const [began = 0] = revisions;
  assert.deepEqual(revisions, [began, began + 1, began + 2, began + 3]);
  assert.deepEqual(new Set(told.slice(0, -1).map((line) => line["task"])), new Set([task]));
});

/**
 * A line of the log is one line, however many reads bring it.
 *
 * Scenario: a server's output handed over in five parts: the first line with the start of the
 * second, the middle of the second, its end with the start of the third, the third's end, and
 * nothing more.
 *
 * Expected behavior:
 * - the lines kept are the three, each whole, and both waits for the output have settled.
 */
test("a line of the log that comes in parts is whole", async () => {
  const lines = [
    '{"event":"server.ready"}',
    '{"event":"act.landed","act":"send"}',
    '{"event":"server.stopped"}',
  ];
  const [first = "", second = "", third = ""] = lines;
  const printed = new Printed();

  printed.came(`${first}\n${second.slice(0, 9)}`);
  printed.came(second.slice(9, 20));
  printed.came(`${second.slice(20)}\n${third.slice(0, 5)}`);
  printed.came(`${third.slice(5)}\n`);
  printed.ended();
  await Promise.all([printed.spoke, printed.over]);

  assert.deepEqual(printed.lines, lines);
});

/**
 * Each read of the log gives lines of its own, which the test may change.
 *
 * Scenario: a program that says it is ready, is stopped, and whose log is read twice, a line of the
 * first read changed, and the list emptied, before the second.
 *
 * Expected behavior:
 * - the second read holds `server.ready`, as the program said it.
 */
test("a change to a log that was read changes no later one", async (t) => {
  folderOf(t);
  const served = await serve({ program: serving(`${READY}; ${RUNS_ON}`) });
  await served.stop();

  const changed = served.log;
  Object.assign(changed[0] ?? {}, { event: "changed" });
  Reflect.set(changed, "length", 0);

  assert.deepEqual(served.log, [FIRST]);
});

/**
 * What a program prints beside its log, and a line that its end cut short, are no lines of the log;
 * a name the client does not know is.
 *
 * Scenario: a program that says it is ready, then prints a launcher's note, a number, an empty line,
 * a list 100,000 deep, an event of no known name, and half an event, and ends.
 *
 * Expected behavior:
 * - the log holds `server.ready` and the event of no known name, as it was printed.
 */
test("a log's line that is no object or was cut short is left out", async (t) => {
  folderOf(t);
  const program = serving(
    `${READY}; echo 'a note'; echo 5; echo; head -c 100000 /dev/zero | tr '\\0' '['; echo; echo '{"event":"new.name","level":"info","held":["a"]}'; printf '{"event":'; echo 1 > "$0.done"`,
  );

  const served = await serve({ program });
  await kept(program, "done");
  await served.stop();

  assert.deepEqual(served.log, [FIRST, { event: "new.name", level: "info", held: ["a"] }]);
});

/**
 * A program that prints without end is read, so that it is never held, and not kept.
 *
 * Scenario: 4 MB of what is no `server.ready`, as lines and as one line; and as much whose first
 * line only names `server.ready`: in plain words, in an event of another name, and with no end; each
 * handed over 65,536 characters at a time.
 *
 * Expected behavior:
 * - what is kept of each is under 200,000 characters, and its log is empty.
 */
test("nothing is kept of a program that is no munus", () => {
  const firsts = [
    "y\n",
    "y",
    "no server.ready\n",
    '{"event":"note","of":"server.ready"}\n',
    "server.ready",
  ];

  const lengths = firsts.map((first) => {
    const printed = new Printed();
    const text = first.repeat(Math.ceil(65_536 / first.length)).slice(0, 65_536);
    for (let came = 0; came < 4_000_000; came += text.length) {
      printed.came(text);
    }
    return [JSON.stringify(printed).length < 200_000, printed.log];
  });

  assert.deepEqual(
    lengths,
    firsts.map(() => [true, []]),
  );
});
