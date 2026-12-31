// SPDX-License-Identifier: Apache-2.0
/**
 * What came back to a seat, its news, against a live server in development: the read of it, whole
 * or by pages, which moves nothing; and `showNews`, which hands it to the caller and reports each
 * page once the caller has returned, and returned nothing, and never before. The Python client's
 * `test_news.py`, ported; but that `showNews` awaits an async `show`, which Python's refuses.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { Client } from "../src/client.ts";
import { refused } from "../src/errors.ts";
import type { Served } from "../src/serve.ts";
import type { NewsItem } from "../src/wire/seen.ts";
import { Proxy } from "./proxy.ts";
import { registered, served } from "./served.ts";
import { principalOf } from "./turns.ts";

const server = served();

/** The lines that let one agent send another more tasks than a page of news holds the answers of. */
const RAISED = [
  "limit",
  [
    ["burst", "1000/1m"],
    ["rate", "1000/1h"],
    ["limit for a pair", "1000/24h"],
    ["unattended", "1000"],
  ],
];

/** What a test reads of the asks answered: ana's client, her seat, bo's client and his seat. */
interface Answered {
  readonly ana: Client;
  readonly from: string;
  readonly bo: Client;
  readonly to: string;
}

/** Ana asks bo each of `texts` at his seat, and he answers each with it in capitals. */
async function answered(at: Served, texts: readonly string[]): Promise<Answered> {
  const [ana, from] = await registered(at, "ana");
  const [bo, to] = await registered(at, "bo");
  for (const text of texts) {
    // oxlint-disable-next-line no-await-in-loop -- the order of the answers is what a test reads
    const sent = await ana.send(from, to, text);
    const task = sent.opened[0]?.fact ?? "";
    // oxlint-disable-next-line no-await-in-loop -- a task is taken before it is answered
    await bo.take(to, task);
    // oxlint-disable-next-line no-await-in-loop -- the order of the answers is what a test reads
    await bo.answer(to, task, text.toUpperCase());
  }
  return { ana, from, bo, to };
}

/** The mark of each report of news that `proxy` passed, in order. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the proxy, read
function reports(proxy: Proxy): string[] {
  return proxy.bodies.flatMap((body) => {
    const shape: unknown = JSON.parse(body);
    const news = field(shape, "news");
    return news === undefined ? [] : [String(field(news, "mark"))];
  });
}

/** The field `name` of `value`, where it is an object that has one. */
function field(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null ? Reflect.get(value, name) : undefined;
}

/** `count` texts to ask, each its own. */
function questions(count: number): string[] {
  return Array.from({ length: count }, (_, n) => `question ${n}`);
}

/**
 * A read of a seat's news gives each answer and ending, whole or by pages, and gives them again to
 * the next read.
 *
 * Scenario: ana asks bo a thing and he answers it, then asks him another, which he refuses; she
 * reads her news, then a page of one item and the page after it; bo reads his, and ana reads bo's.
 *
 * Expected behavior:
 * - her news holds the message that joined the first task, that task's ending, naming the message
 *   as its `answer`, and the second's, refused as declined, each with a mark of its own;
 * - the pages hold the first item, with `more`, and the other two, with none;
 * - bo's news is empty, his work not in it; and ana, who does not attend his seat, sees `nothing`.
 */
test("a read of the news gives what came back and moves nothing", async () => {
  const { ana, from, bo, to } = await answered(server(), ["status?"]);
  const sent = await ana.send(from, to, "and the other?");
  const second = sent.opened[0]?.fact ?? "";
  await bo.take(to, second);
  await bo.refuse(to, second, { reason: "declined" });

  const { news } = await ana.readNews(from);
  const { news: page } = await ana.readNews(from, { first: 1 });
  const { news: rest } = await ana.readNews(from, { first: 100, after: page?.more ?? "" });

  const [joined, ended, declined] = news?.items ?? [];
  assert.deepEqual([joined?.word, joined?.about], ["joined", ended?.fact]);
  assert.deepEqual([ended?.ending, ended?.answer], ["completed", joined?.fact]);
  assert.deepEqual(
    [declined?.fact, declined?.ending, declined?.detail],
    [second, "refused", "declined"],
  );
  assert.equal(new Set(news?.items.map((item) => item.mark)).size, 3);
  assert.deepEqual([...(page?.items ?? []), ...(rest?.items ?? [])], news?.items);
  assert.deepEqual([page?.items.length, rest?.more], [1, undefined]);
  assert.deepEqual(await bo.readNews(to), { news: { items: [] } });
  assert.deepEqual(await ana.readNews(to), { nothing: {} });
});

/**
 * `showNews` hands every item over, reports the last one's mark after, and has nothing to hand
 * over then.
 *
 * Scenario: bo answers two things ana asked; through a proxy that keeps what it passes, she shows
 * her news with a `show` that reads the message of each joined item, twice over.
 *
 * Expected behavior:
 * - `show` is called once, with the four items, and has read `STATUS?` and `DOCS?` while no report
 *   has been made, though it awaits;
 * - one report is made, of the fourth item's mark, and `showNews` answers its `kept`, `4`;
 * - the second time it calls nothing, reports nothing and answers `undefined`; and so it does at
 *   bo's seat, which ana does not attend.
 */
test("the news is reported once the caller has returned of it", async () => {
  const { from, to } = await answered(server(), ["status?", "docs?"]);
  const proxy = await Proxy.start(server().api, 0);
  const through = new Client({
    server: proxy.url,
    token: () => server().token,
    principal: principalOf(from),
  });
  const handed: string[][] = [];
  const read: unknown[] = [];
  const before: string[][] = [];
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's items, read
  const show = async (items: readonly NewsItem[]): Promise<void> => {
    handed.push(items.map((item) => item.mark));
    for (const item of items.filter(({ word }) => word === "joined")) {
      // oxlint-disable-next-line no-await-in-loop -- the order of the messages is what the test reads
      const { message } = await through.readMessage(from, item.fact);
      read.push(message?.text);
    }
    before.push(reports(proxy));
  };

  try {
    const kept = await through.showNews(from, show);
    const again = await through.showNews(from, show);
    const another = await through.showNews(to, show);

    assert.deepEqual([handed.length, handed[0]?.length, read], [1, 4, ["STATUS?", "DOCS?"]]);
    assert.deepEqual(before, [[]]);
    assert.deepEqual(reports(proxy), [handed[0]?.at(-1)]);
    assert.deepEqual([kept, again, another], [{ kept: "4" }, undefined, undefined]);
  } finally {
    await proxy.close();
  }
});

/**
 * A page that `show` throws on is not reported, and is handed over again, the page before it not.
 *
 * Scenario: the owner raises the limits on what one agent sends another; bo answers 51 things ana
 * asked, two items of news each; she shows her news with a `show` that throws on its second page,
 * then with one that throws on none.
 *
 * Expected behavior:
 * - the first call hands over 100 items, then the last two, and throws what `show` threw;
 * - the second hands over those two alone, and answers `kept`, `102`.
 */
test("news whose caller throws is not reported and comes again", async () => {
  await server()
    .client("owner")
    .act({ act: "rule", as: "owner", declared: [RAISED] });
  const { ana, from } = await answered(server(), questions(51));
  const handed: (readonly NewsItem[])[] = [];
  const gone = new Error("the agent is gone");

  const failing = ana.showNews(from, (items) => {
    handed.push(items);
    if (handed.length === 2) {
      throw gone;
    }
  });
  await assert.rejects(failing, (error: unknown) => error === gone);
  const kept = await ana.showNews(from, (items) => {
    handed.push(items);
  });

  assert.deepEqual(
    handed.map((items) => items.length),
    [100, 2, 2],
  );
  assert.deepEqual(handed[1], handed[2]);
  assert.deepEqual(kept, { kept: "102" });
});

/**
 * A `show` that gives anything back throws `TypeError`, and nothing of its page is reported: what a
 * generator or a lazy iterator returns has shown nothing yet, and `false` reports nothing either,
 * awaited or not. The type refuses each before it runs.
 *
 * Scenario: bo answers a thing ana asked; through a proxy that keeps what it passes, she shows her
 * news with a generator function, with one that returns an iterator nobody reads, with one that
 * returns `false`, and with an async one that resolves to `false`; each that runs keeps what it was
 * handed.
 *
 * Expected behavior:
 * - each throws `TypeError`, which names the type of what came back, and says that `show` returns
 *   nothing, and throws to keep a page as news;
 * - the first two have shown no item, and the others both, each time; no report is made, and her
 *   news holds what it held.
 */
test("a show that returns anything throws and its page stays news", async () => {
  const { ana, from } = await answered(server(), ["status?"]);
  const proxy = await Proxy.start(server().api, 0);
  const through = new Client({
    server: proxy.url,
    token: () => server().token,
    principal: principalOf(from),
  });
  const news = await ana.readNews(from);
  const shown: NewsItem[] = [];
  const thrown = async (call: Promise<unknown>): Promise<readonly [unknown, number]> => {
    const error = await call.catch((raised: unknown) => raised);
    return [error, shown.length];
  };

  const calls = [
    await thrown(
      // @ts-expect-error -- a generator is what the type refuses, and the run-time check is for
      through.showNews(from, function* each(items) {
        for (const item of items) {
          shown.push(item);
          yield item;
        }
      }),
    ),
    await thrown(
      // @ts-expect-error -- as above, of an iterator nobody reads
      through.showNews(from, (items) => items.values()),
    ),
    await thrown(
      // @ts-expect-error -- as above, of a value
      through.showNews(from, (items) => {
        shown.push(...items);
        return false;
      }),
    ),
    await thrown(
      // @ts-expect-error -- as above, of a promise of a value
      through.showNews(from, async (items) => {
        shown.push(...items);
        await Promise.resolve();
        return false;
      }),
    ),
  ];
  await proxy.close();

  const types = ["object", "object", "boolean", "boolean"];
  for (const [nth, [error]] of calls.entries()) {
    assert.ok(error instanceof TypeError);
    const { message } = error;
    const type = `a value of type \`${types[nth]}\``;
    const said = `\`show\` returned ${type}, not undefined, so its page is not reported`;
    assert.ok(message.startsWith(said), message);
    assert.ok(message.endsWith("To keep a page as news, throw."), message);
  }
  assert.deepEqual(
    calls.map(([, count]) => count),
    [0, 0, 2, 4],
  );
  assert.deepEqual(reports(proxy), []);
  assert.deepEqual(await ana.readNews(from), news);
});

/**
 * A page is reported by the mark of its last item as it was served, though `show` emptied the list
 * it was handed.
 *
 * Scenario: bo answers two things ana asked; she shows her news with a `show` that empties its
 * list.
 *
 * Expected behavior:
 * - `show` is handed the four items once, and `showNews` answers `kept`, `4`;
 * - her news is empty then.
 */
test("a page is reported by its own last mark whatever show does to its list", async () => {
  const { ana, from } = await answered(server(), ["status?", "docs?"]);
  const handed: number[] = [];

  const kept = await ana.showNews(from, (items) => {
    handed.push(items.length);
    Reflect.set(items, "length", 0);
  });

  assert.deepEqual([handed, kept], [[4], { kept: "4" }]);
  assert.deepEqual(await ana.readNews(from), { news: { items: [] } });
});

/**
 * A report whose mark is none of the seat's throws the refusal of its reason, and moves nothing.
 *
 * Scenario: bo answers a thing ana asked; she reports her news by the mark of its last item with a
 * figure put after it.
 *
 * Expected behavior:
 * - it throws `Refused`, `malformed`, its `said` telling her to read the seat's news again;
 * - her news holds what it held.
 */
test("a mark of no item throws malformed", async () => {
  const { ana, from } = await answered(server(), ["status?"]);
  const seen = await ana.readNews(from);
  const mark = `${seen.news?.items.at(-1)?.mark}0`;

  await assert.rejects(ana.signal({ news: { as: { seat: from }, mark } }), (error: unknown) => {
    assert.ok(refused(error, "malformed"));
    const { said } = error.details;
    assert.ok(typeof said === "string");
    assert.ok(said.includes(`\`${mark}\` is none of this seat's now: read the seat's news again`));
    return true;
  });

  assert.deepEqual(await ana.readNews(from), seen);
});
