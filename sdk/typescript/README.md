# @munus/client

The TypeScript client of [munus](https://github.com/multistable/munus) over its HTTP API: its calls, the wire's shapes as types, its reasons, its refusal and failures as errors, an act's digest, and `@munus/client/serve`, which starts munus for a test. It has no dependency, and runs on Node 22.24 or later.

```sh
npm install @munus/client
```

## A first test

`serve()` starts `munus serve` in development and in memory, at a port the system chooses, and answers once it is ready; `served.client(principal)` is a client of it. The program is munus itself, installed as [the install guide](https://github.com/multistable/munus/blob/main/docs/install.md) says. This file runs as it is, with `node --test`:

<!-- tests/consumer/readme.ts -->

```ts
import assert from "node:assert/strict";
import { after, test } from "node:test";

import { refused } from "@munus/client";
import { serve } from "@munus/client/serve";

// `munus serve` in development, at a port the system chooses.
const served = await serve();
after(() => served.stop());

const owner = served.client("owner");
const ana = served.client("ana");
const bo = served.client("bo");

/**
 * Bo answers the task ana sent, and ana's wait gives her the answer.
 *
 * Scenario: the owner lets any principal register as an `agent`; ana and bo register; ana sends
 * bo a task, which bo takes and answers.
 *
 * Expected behavior:
 * - ana's wait on the task gives bo's answer, `all well`;
 * - the task is closed: bo cannot take it again.
 */
test("ana sends bo a task, and bo answers it", async () => {
  await owner.rule("agent", { eligible: "any", scope: "key" });
  await ana.register("agent/ana");
  await bo.register("agent/bo");

  const receipt = await ana.send("agent/ana", "agent/bo", "status?");
  const task = receipt.opened?.[0]?.fact ?? "";
  await bo.take("agent/bo", task);
  await bo.answer("agent/bo", task, "all well");
  const waited = await ana.waitTask("agent/ana", task, { seconds: 0 });

  assert.equal(waited.answer?.text, "all well");
  await assert.rejects(bo.take("agent/bo", task), (error) => refused(error, "closed"));
});
```

<!-- end -->

Installed from npm beside the client, the program is the package of this platform that `@munus/munus` chose; a script of `package.json` finds it on the path, and elsewhere this line names it to `serve`, under npm and pnpm alike:

```sh
npm install --save-dev @munus/client @munus/munus
export MUNUS_BIN="$(node -p 'require.resolve(`@munus/${process.platform}-${process.arch}/bin/munus`, { paths: [require.resolve("@munus/munus/package.json")] })')"
```

## Test against munus

A test that is about a limit, or about who may take a role, gives the server its own, and reads what the server's log says of it:

<!-- tests/consumer/limits.ts -->

```ts
import assert from "node:assert/strict";
import { test } from "node:test";

import { refused } from "@munus/client";
import { serve } from "@munus/client/serve";

const AGENT = { name: "agent", match: "exact", lease: "none", scope: "key", eligible: "any" };

/**
 * A second message within the minute is refused, and lands once the minute has passed.
 *
 * Scenario: a server whose clock is held, given the role `agent` and a limit of one message a
 * minute; ana sends bo two messages, then the second again a minute on.
 *
 * Expected behavior:
 * - the second is refused by the limit, `burst`, and lands a minute on;
 * - the server's log holds that one refusal.
 */
test("ana sends one message a minute", async () => {
  const served = await serve({ held: true, roles: [AGENT], limits: { burst: "1/1m" } });
  try {
    const ana = served.client("ana");
    await ana.register("agent/ana");
    await served.client("bo").register("agent/bo");

    await ana.send("agent/ana", "agent/bo", "one");
    const second = ana.send("agent/ana", "agent/bo", "two");
    await assert.rejects(second, (error) => refused(error, "burst"));
    await served.moved((await served.now()) + 60);
    await ana.send("agent/ana", "agent/bo", "two");
  } finally {
    await served.stop();
  }

  const refusals = served.log.filter((line) => line["event"] === "act.refused");
  assert.deepEqual(
    refusals.map((line) => line["reason"]),
    ["burst"],
  );
});
```

<!-- end -->

The program is the one `serve({ program })` names, else the one the variable `MUNUS_BIN` names, else `munus` on the path, as npm puts `@munus/munus`'s for a script of `package.json`. `serve` starts only the munus of the client's own version, and rejects for any other program, saying why. It gives the program one variable of the shell's, `PATH`, so the server reads none of the shell's `MUNUS_` variables. A launcher that finds its munus by another variable, as npm's does by `MUNUS_BINARY`, does not find it under `serve`: name that munus with `MUNUS_BIN` or `program`. It runs on Linux and macOS, which munus is built for.

- `served.client(principal)` is a `Client` that holds the server's token, and takes `Client`'s other options. A runtime that is handed a URL and a token is given `served.api` and `served.token`.
- `roles` and `limits` are the server's settings `charter.roles` and `charter.limits`, in the forms [the settings](https://github.com/multistable/munus/blob/main/docs/settings.md) give: a list of roles, each naming its five fields, and a value for each limit's name. The server makes each stand before it is ready. With a role given, no agent's start declares one, and the owner's `rule` of a role or a limit given is refused. One that the server does not take rejects with `Refused`, of the reason `settings_refused`, whose `details.change` says what to change.
- `served.log` is what the server's log says so far, an object for each line, with the names and the fields that [the log's events](https://github.com/multistable/munus/blob/main/docs/events.md) list. Its first line, `server.ready`, is without the `token`. An act may be answered before its line has come, so a test reads the lines of its last acts once `stop()` has answered, when each line the server wrote is there.
- With `held: true` the server's clock stands still: `served.moved(to)` moves it to `to`, in whole seconds since 1970, and answers the time it holds; a `to` before that time rejects with `RangeError` and moves nothing. `served.now()` reads it. Any other refusal of the server's is `Refused`, and a server that runs and gives no answer is `Unreachable`. Both calls reject without `held: true`, and once the server has ended, saying how.
- The server ends at `served.stop()`, at the end of an `await using` block, or at a normal exit of the process that started it, and the empty folder it ran in is removed. A process that a signal kills, by Ctrl-C or by its parent at a time limit, leaves it running, and its folder there, and so does a worker thread that is terminated, as one is when the main thread calls `process.exit`. To find what a test left, run `export TMPDIR="$(mktemp -d)"` in a shell, then the test from that same shell: once the test has ended, `lsof -t +D "$TMPDIR"` in that shell prints the process ids of the programs left there, a launcher's among them, which `kill` ends. Set for the test's command alone, `TMPDIR` is not what the shell gives `lsof`, and on macOS the shell's own names a folder that other programs use. Without a folder of its own, look for `munus serve --port 0` whose working directory is named `munus-serve-…` and whose parent process, or its launcher's, has ended, or, where a worker thread was terminated, may still run. A stop does not end what left the program's process group, and rejects where that still holds the program's output.

## What each entry needs

- `@munus/client` uses only `fetch`, `AbortSignal`, Web Crypto, `TextEncoder`, `setTimeout` and `performance`, so it runs wherever those exist. A consumer's TypeScript needs their types and nothing of Node's: `"lib"` holding `"dom"` (or a runtime's own types of them), and `"types"` may be `[]`.
- `@munus/client/serve` runs on Node alone, and its consumer's `"types"` holds `"node"`.

## A client

`new Client({ server, token })` sends the acts, signals, reads and waits of one principal, `principal`, in one space, `space`, of a server. A server is `https://<host>[:<port>]`, or plain `http://` on this machine, `127.0.0.1`, `[::1]` or `localhost`; any other is refused, so a token never crosses the network in clear. Trust is the runtime's, and the client turns none of its check off: Node trusts its own authorities and those in the file `NODE_EXTRA_CA_CERTS` names as the process starts; Deno its Mozilla list, `DENO_CERT`, `NODE_EXTRA_CA_CERTS` from 2.8, and `DENO_TLS_CA_STORE=system`; Bun its own list, `SSL_CERT_FILE` and `NODE_USE_SYSTEM_CA=1`. `token` is a function, called for every attempt, so a token is always fresh; a call answered 401 calls it again, once. Times the client takes are milliseconds: `timeout` for one attempt, `deadline` for the whole call. Each call takes `signal`, an `AbortSignal`.

Plain `http` reaches this machine alone, where the Python and Rust clients also reach a private network's address, which they check where they connect, an address `fetch` does not give: use `https`, or a port-forward on this machine. A certificate's fault is named apart only where Node names it by a code of its list; any other failure of the handshake, one Node calls `UNSPECIFIED` among them, is not named apart as they name it, since the runtime does not say whether the request had left: it fails as any call that may have been sent.

A wait is held by the server: `waitTask(as, task, { seconds })` answers once the task ends, with the answer beside it in `answer`, its `text` what it says; `waitSeat(seat)` once a task waits at a runtime's own seat; `waitChanged(seat, task, { joined, position })` once the task changes past what the seat saw. Its `seconds` are a whole number from 0 to 300, 60 where none are given; a wait whose connection drops asks again for the seconds left of it.

What came back to a seat, the answers, the endings and the messages that joined its tasks, is its news: `showNews(seat, async (items) => { … })` hands it to the function given, a page of at most 100 items at a time, and reports each page as shown once that function's promise resolves to nothing, so that the next call starts after it. An item names a message and does not carry its text: the function reads it, `readMessage(seat, item.fact)` where the item's `word` is `joined`, and returns only once its agent has been shown every item, since a page reported is handed over no more. Where it throws, its page is not reported and comes again at the next call; so it does where it returns or resolves to anything, as a generator does before it has shown an item, which throws `TypeError`. `readNews(seat, { first, after })` reads the same and reports nothing.

## A notice to a group

`send` takes a list of seats as well as one: the list is one selection, with a task at each seat, and the receipt names their message. A list of no seat is refused `empty_selection`, and one naming a seat twice `selection_repeats`, before anything is sent. With `{ plan: true }` the send is a plan, which sends nothing: its receipt's `plan` holds the digest an apply names, and `expires`, an instant in seconds, is when it lapses unapplied. `readGated(as, gated)` shows what munus stored, the very form the digest is made of; `applyRead(as, seen)` applies the plan that read shows, by the digest the client computes from it, and `apply(as, digest)` the plan of a digest you hold. Follow the notice by its message: `wait(as, { message }, { seconds: 0 })` lists each task in the order sent, where it stands or how it ended. An apply whose plan no longer waits, or whose pass failed, is refused `plan_ended`: `details.state` says how the plan ended, and where its pass failed `receipt` is the apply's own; make the plan again once what `state` names is fixed.

<!-- tests/consumer/group.ts -->

```ts
import assert from "node:assert/strict";
import { after, test } from "node:test";

import { serve } from "@munus/client/serve";

const served = await serve();
after(() => served.stop());

const owner = served.client("owner");
const ana = served.client("ana");

/**
 * Ana plans a notice to two deals, reads the plan, applies what she read, and follows the notice
 * by its message.
 *
 * Scenario: the owner lets any principal register as an `agent`; ana registers; she plans a notice
 * to `agent/d-101` and `agent/d-102`, reads the plan, applies it, and waits for no seconds on the
 * message it opened.
 *
 * Expected behavior:
 * - the plan's read lists the two deals in the order given;
 * - the wait lists a task at each deal, in that order, each still waiting for its runtime.
 */
test("ana plans a notice to two deals, applies what she read, and follows its message", async () => {
  await owner.rule("agent", { eligible: "any", scope: "key" });
  await ana.register("agent/ana");
  const deals = ["agent/d-101", "agent/d-102"];

  const planned = await ana.send("agent/ana", deals, "Carrier X paused quotes.", { plan: true });
  const seen = await ana.readGated("agent/ana", planned.opened[0]?.fact ?? "");
  const applied = await ana.applyRead("agent/ana", seen);
  const message = applied.opened[0]?.fact ?? "";
  const report = await ana.wait("agent/ana", { message }, { seconds: 0 });

  assert.deepEqual(seen.gated?.plan?.form?.to, deals);
  assert.deepEqual(
    report.seen.map((each) => [each.task?.to, each.task?.position]),
    deals.map((deal) => [deal, "waiting"]),
  );
});
```

<!-- end -->

## A runtime's turn

`client.turn(seat)` is a turn at a runtime's seat: `pull(tasks)` fetches what the seat holds into it and answers what it shows; `answer`, `refuse`, `release` and `take` act on a task as the seat. `send(to, content)` sends a message as the seat and names the turn by itself, so that the task it opens is made under the task the turn fetched; where the turn fetched several, `{ parent: task }` says which of them the message is for, and munus refuses a message that opens a new task and names none, `parent_unnamed`. Before a pull of the turn has been answered, a message is sent under no turn. `turn.run(async (turn) => { … })` ends the turn when its body returns: it reports, then attends. A cursor is reported for each task the turn showed, in the order shown, but for one it answered, refused or gave back itself, or may have, and has not taken again; the attend then completes each task so reported that its seat still holds and has not taken on. A report that comes to no answer is the last made, and its task and those after it may stay held. Where the body throws, the error comes back as it was and the turn neither pulls nor attends, so its tasks stay held until the turn's line, an hour from its first pull, and are never completed for an attention they did not get.

A pull that fails after an attempt of it may have reached munus, or comes to no answer, may have fetched its tasks, so the end pulls each again first; where that shows a task the runtime never saw, the end hands it back, now shown, and `run` throws `UnseenTasks` with the turn still open: handle each of `tasks`, then `end()` the turn again. An `end` left `unsure` keeps its attend, and a later `end` sends that attend again. Once the turn has ended, `await turn.carried()` lists the tasks it leaves held; the next turn takes them as `client.turn(seat, { carry })` and hands them back before it ends.

## A runtime's door

A runtime that opens a door, `client.door(registration, url)`, answers in its own server the bells munus rings it with, and the wakes' calls where its card says it may be woken ([how a door is rung](https://github.com/multistable/munus/blob/main/docs/doors.md)). `Door` makes the door's checks, in order: the bearer token, by the `verified` it is given; the body's `content-digest`; the body's shape; and its time, by `now`, in seconds. `door.came(headers, body)` gives `{ kind: "bell", bell }` or `{ kind: "call", call }`, and `door.bell` and `door.call` read one kind. The body is the bytes as they came, never a text. What a check refuses is a `DoorRefused`: `what` is `bell` or `call`, `check` says which check, and `status` is what the door answers, which munus reads as no answer and rings again. A door in a server that hands it a `Request`:

<!-- tests/consumer/door.ts -->

```ts
import { timingSafeEqual } from "node:crypto";

import { Door, REPLY_TYPE, called, doorRefused, reply } from "@munus/client";

/** A door that lets in `token` alone: each bell answered `taken`, each wake's call `ok`. */
export function answering(
  token: string,
  now = (): number => Date.now() / 1000,
): (request: Request) => Promise<Response> {
  const expected = Buffer.from(token);
  const verified = (given: string | undefined): boolean =>
    given !== undefined &&
    Buffer.byteLength(given) === expected.length &&
    timingSafeEqual(Buffer.from(given), expected);
  const door = new Door({ verified, now }); // `now` in seconds, as munus counts them
  const headers = { "content-type": REPLY_TYPE };
  return async (request: Request): Promise<Response> => {
    try {
      const came = await door.came(request.headers, new Uint8Array(await request.arrayBuffer()));
      return new Response(came.kind === "bell" ? reply("taken") : called(), { headers });
    } catch (error) {
      if (!doorRefused(error)) throw error;
      return new Response("{}", { status: error.status, headers });
    }
  };
}
```

<!-- end -->

The token is the secret, so it is compared in constant time, as above. Where `node:crypto` is not there, use the platform's own constant-time comparison; with Web Crypto alone, sign the expected token once with an HMAC key and check each token given with `crypto.subtle.verify`.

## When a call fails

A call fails with one of six errors. Each has `kind`, `why`, what happened, and `fix`, what to do next; `Failure` is their union, so a `switch` on `kind` reads each one's own fields. A release may add a kind, so a `switch` keeps a `default` branch for a kind it does not know, and a kind added is not a break:

- `refused`: munus refused it. `reason` names why, one of `REASONS`, with `details` and a `fix`, and `answers` who can clear it: `caller`, `owner` or `operator`, a later member as its text, and `undefined` for a reason this client does not know that carries none, so a `switch` keeps a `default` branch; `refused(error, "closed")` asks for one reason.
- `unsure`: an act that may or may not have landed. Send it again with `client.again(error.retry)`, as often as it takes: it lands once. A `Retry` is JSON (`JSON.stringify(retry)`, `await Retry.fromJSON(text)`), in the one shape every munus client keeps, so a later process, of this client or another, can send it. `again` sends a retry only to its own server, space and principal: one whose `server` this client writes otherwise than its own throws `RangeError` and is never sent. A server's host is taken only where it is plain, so that every munus client reads it as the host it connects to: a name of ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no number (a name outside ASCII in its `xn--` form), an IPv4 address of four decimal numbers from 0 to 255 with no leading zero, or an IPv6 address in brackets; any other throws `RangeError`. An `Unsure` after a timeout may be a server that was never reached; `again` settles it either way.
- `unauthenticated`: the server did not take the token, read twice. Give a token it trusts.
- `not_the_shape`: the answer is none of munus's. On a first call it means the address is not a munus server's, or something stands in front of it: check the address; nothing was recorded.
- `unreachable`: a read, a signal or a wait came to no answer by its deadline, or its host cannot be reached. Make it again.
- `untrusted`: the server's certificate is not one the runtime trusts for its host, and nothing was sent. Name its authority in `NODE_EXTRA_CA_CERTS`, or tell whoever runs the server; never write the server `http://`.

A caller's own mistake, found before anything is sent, is a `RangeError` or a `TypeError` that names it.
