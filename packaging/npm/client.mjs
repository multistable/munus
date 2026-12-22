// SPDX-License-Identifier: Apache-2.0
// Runs the TypeScript client as a person who installed its npm package runs it. Copied into a
// project whose one dependency is the package, and run there, it imports both entries; starts
// `munus serve` through `serve()`, the program `MUNUS_BIN` names; has one principal send another a
// task, which the other takes and answers; waits on the task for no seconds; stops the program;
// and prints one line of JSON, `ok` true where the wait gave the answer and the task is closed,
// and `command` `client`, which `package.py answer --command client` holds. It reads nothing of
// the network: the program and the package are installed first.
import { readFileSync } from "node:fs";

const { dependencies } = JSON.parse(readFileSync("package.json", "utf8"));
const names = Object.keys(dependencies ?? {});
if (names.length !== 1) {
  console.error(`client.mjs: the project depends on ${JSON.stringify(names)}, and on the client alone`);
  process.exit(1);
}
const [name] = names;
const { refused } = await import(name);
const { serve } = await import(`${name}/serve`);

const served = await serve();
try {
  const owner = served.client("owner");
  const ana = served.client("ana");
  const bo = served.client("bo");
  await owner.rule("agent", { eligible: "any", scope: "key" });
  await ana.register("agent/ana");
  await bo.register("agent/bo");
  const receipt = await ana.send("agent/ana", "agent/bo", "status?");
  const task = receipt.opened?.[0]?.fact ?? "";
  await bo.take("agent/bo", task);
  await bo.answer("agent/bo", task, "all well");
  const waited = await ana.waitTask("agent/ana", task, { seconds: 0 });
  const closed = await bo.take("agent/bo", task).then(
    () => false,
    (error) => refused(error, "closed"),
  );
  const answer = waited.answer?.text ?? null;
  console.log(JSON.stringify({ ok: answer === "all well" && closed, command: "client", package: name, answer, closed }));
} finally {
  await served.stop();
}
