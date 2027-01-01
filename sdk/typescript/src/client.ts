// SPDX-License-Identifier: Apache-2.0
/**
 * The client of munus over its HTTP API: an act, a signal or a read at a time, each a `POST` under
 * `/v1/spaces/<space>/`, sending one of the wire's shapes and answered with another, or with the
 * wire's problem, thrown as `Refused`.
 *
 * **Whether an act was recorded.** An act carries the id its author made before it was first sent,
 * and every attempt sends the same bytes, the text `JSON.stringify` wrote of the very value the
 * digest read. A call ends sure, where an answer says whether the act was recorded, or unsure,
 * where none does, throwing `Unsure` with the act's `Retry`. The verdict over the attempts is the
 * Python client's, line for line (`attempt.ts`).
 *
 * The token is read from the callable the caller gives at every attempt, and one a header cannot
 * carry, or past `LONGEST_TOKEN` bytes, is refused, `RangeError`, before anything is sent; in
 * development the principal is stated in `munus-principal`, which the server believes there alone.
 * The client keeps no token between calls; of what its calls answered it keeps the receipt of each
 * act a turn watches, until the turn ends, and the hold and the incarnation its registrations were
 * answered with, which its acts as those seats say they are made under.
 *
 * Every call takes the caller's `AbortSignal`. Times the client keeps are milliseconds; times the
 * wire keeps, a deadline or a wait's seconds, are the wire's seconds. A wait states its seconds at
 * every attempt, 60 where none are given, as the Rust client does: all of them at its first, and
 * the whole seconds left of them after (`called`), so that a wait whose connection drops ends
 * within its own time.
 */

import { begun, cardOf, doorOf, madeAs, ruleDeclared, sendDeclared, underOf } from "./acts.ts";
import type { Carding, Ruling, Sending } from "./acts.ts";
import { called, sent } from "./attempt.ts";
import type { Calling, Reached } from "./attempt.ts";
import { origin, written } from "./server.ts";
import { digestOfPlan, problem, sendable } from "./digest.ts";
import type { Fields, Value } from "./digest.ts";
import { NotTheShape, Refused, listOf, notTheShape, refused, unauthenticated } from "./errors.ts";
import type { Json } from "./json.ts";
import { Retry } from "./retry.ts";
import { Turn } from "./turn.ts";
import type { TurnOptions } from "./turn.ts";
import type { Act, Under } from "./wire/act.ts";
import type { Thing } from "./wire/read.ts";
import type { Receipt } from "./wire/receipt.ts";
import type { MessageSeen, NewsItem, NewsSeen, Seen } from "./wire/seen.ts";
import type { Signal } from "./wire/signal.ts";
import type {
  CardKept,
  CursorKept,
  DoorKept,
  NewsKept,
  PullKept,
  Signalled,
} from "./wire/signalled.ts";
import type { Waited } from "./wire/waited.ts";

/** How a client is made. Times are milliseconds. */
export interface ClientOptions {
  /**
   * The server's URL: `https://<host>[:<port>]`, its certificate trusted as the runtime trusts it
   * (Node's own authorities and `NODE_EXTRA_CA_CERTS`), or `http://<host>[:<port>]` on this
   * machine, its host `127.0.0.1`, `[::1]` or `localhost` (`server.ts`).
   */
  readonly server: string;
  /** Called for the bearer token at every attempt; the white space round what it gives is left out. */
  readonly token: () => string | Promise<string>;
  /** The principal, stated in development; left out where the token says who calls. */
  readonly principal?: string;
  /** The space: `dev` where none is given. */
  readonly space?: string;
  /** How long one attempt waits for its answer, beside what a wait holds: 10 000. */
  readonly timeout?: number;
  /** How long every attempt of one call may take: 10 000. */
  readonly deadline?: number;
  /** The first pause between attempts, which doubles: 50. */
  readonly pause?: number;
  /** The longest pause between attempts: 1 000. */
  readonly longest?: number;
}

/** An act as the wire spells it, its id left out where the client is to make one. */
export type Unnamed = Omit<Act, "id"> & { readonly id?: string };

/** What every call takes: the caller's signal, which ends it. */
export interface CallOptions {
  readonly signal?: AbortSignal;
}

/** What a wait takes beside: how long the server holds it, in the wire's seconds. */
export interface WaitOptions extends CallOptions {
  /**
   * The seconds the server holds the wait, a whole number from 0 to 300, 60 where none are given,
   * 0 answered at once; any other is refused, `RangeError`, before anything is sent.
   */
  readonly seconds?: number;
}

/** A wait on a task or a message, and what it waits for: its end, or a question asked as well. */
export interface UntilOptions extends WaitOptions {
  readonly until?: "ended" | "asked";
}

/** A holder's wait on a task for a change past what it saw (§1.3). */
export interface ChangeOptions extends WaitOptions {
  /** How many messages it saw joined to the task. */
  readonly joined: number;
  /** The position it saw the task in. */
  readonly position: string;
}

/** The page of a seat's news that a read asks for. */
export interface NewsOptions extends CallOptions {
  /** The most items the answer holds, a whole number from 1 to 100: every one where none is given. */
  readonly first?: number;
  /** The `more` of an earlier answer: the items after those it held. */
  readonly after?: string;
}

/** What a wait answers: the wire's `Waited`, and, where an answer ended the one task it sees, that message. */
export type WaitedWithAnswer = Waited & { answer?: MessageSeen };

/** How long a wait given no seconds is held, in the wire's seconds: the server's own. */
const WAIT = 60;

/** The most seconds the server holds a wait. */
const LONGEST_WAIT = 300;

/** The most items of a list that a read may ask for in one answer, its `first`. */
const LONGEST_PAGE = 100;

/** What every act takes beside: the id it is sent under, made by the client where none is given. */
export interface ActOptions extends CallOptions {
  readonly id?: string;
}

/** A turn's pull: `Client.pull`, setting `reached` once an attempt may have reached the plane. */
let pulling: (
  client: Client,
  as: string,
  turn: string,
  tasks: readonly string[],
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the call sets
  reached: Reached,
  options: CallOptions,
) => Promise<PullKept>;

/** A client of one munus server, in one space, as one principal. */
export class Client {
  readonly server: string;
  readonly space: string;
  readonly principal: string | undefined;
  readonly timeout: number;
  readonly deadline: number;
  readonly pause: number;
  readonly longest: number;
  readonly #calling: Calling;
  /** What the acts made as each seat this client registered say they are made under. */
  readonly #under = new Map<string, Under>();
  /**
   * The last hold each seat's registrations were answered with together with an incarnation, and
   * that incarnation.
   */
  readonly #starts = new Map<string, Under>();
  /** Each act a turn watches, by its id, with its receipt once one came. */
  readonly #watched = new Map<string, Receipt | undefined>();

  static {
    pulling = async (client, as, turn, tasks, reached, options) => {
      const answered = await client.#pulled(as, turn, tasks, reached, options);
      return answered;
    };
  }

  /**
   * A client of `options.server`. Throws `RangeError` for a server it does not call, before its
   * token is read, saying what a server is and nothing of the text, or naming a port `fetch`
   * refuses.
   */
  constructor(options: ClientOptions) {
    const { server, token, principal, space = "dev" } = options;
    const { timeout = 10_000, deadline = 10_000, pause = 50, longest = 1000 } = options;
    const at = origin(server);
    [this.server, this.space, this.principal] = [server, space, principal];
    [this.timeout, this.deadline, this.pause, this.longest] = [timeout, deadline, pause, longest];
    this.#calling = { origin: at, token, principal, space, timeout, deadline, pause, longest };
  }

  // Acts: each answers its receipt, or throws `Refused`, `Unsure` or `Unauthenticated`.

  /**
   * Sends `act`, as the wire spells it, and answers its receipt. An act with no `id` is given one
   * first, which every attempt sends; one whose `id` is not a text is refused, `RangeError`,
   * before anything is sent. Throws `TypeError` or `Refused` (`malformed`) for an act
   * that has no digest (`digestOf`), before anything is sent. The act is read once, at the call:
   * what is sent and what is hashed are what it held then (`sendable`).
   */
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's act as JSON gives it, whose open names the rule reads as mutable
  async act(act: Unnamed | Fields, options: CallOptions = {}): Promise<Receipt> {
    const { id: named, ...rest } = act;
    if (named !== undefined && typeof named !== "string") {
      throw new RangeError(
        `an act's \`id\` is a text where one is given; this one is a ${typeof named}`,
      );
    }
    const id = named ?? `c-${minted()}`;
    const { body, digest } = sendable({ id, ...rest });
    const where = { server: this.#calling.origin, space: this.space, principal: this.principal };
    const retry = new Retry({ ...where, id, digest: await digest, body });
    return this.#kept(retry, false, options.signal);
  }

  /**
   * Sends `retry` again, byte for byte, under its id, and answers the act's receipt: what an
   * `Unsure` asks for, as often as it takes, since the act lands once. A retry may have been sent
   * before, by this client or another, so it is sent as an act that may have landed: only its
   * receipt, or the plane's refusal, makes it sure. An apply whose pass failed throws `Refused`,
   * `plan_ended`, with its receipt, as `apply` does. Throws `RangeError`, before anything is sent,
   * for a retry kept for another server, by its URL in its one written form, or for another space
   * or principal than this client's.
   */
  async again(retry: Retry, options: CallOptions = {}): Promise<Receipt> {
    const ours = [this.#calling.origin, this.space, this.principal];
    if (
      [written(retry.server), retry.space, retry.principal].some(
        (field, index) => field !== ours[index],
      )
    ) {
      throw new RangeError("a retry is sent again only to its own server, space and principal");
    }
    return applied(await this.#kept(retry, true, options.signal));
  }

  /** Sends `retry`, which may have landed before where `landed` says, and keeps the hold it began. */
  async #kept(retry: Retry, landed: boolean, signal: AbortSignal | undefined): Promise<Receipt> {
    const receipt = await sent(this.#calling, retry, landed, signal);
    if (this.#watched.has(retry.id)) {
      this.#watched.set(retry.id, receipt);
    }
    const act: unknown = JSON.parse(retry.body);
    if (typeof act === "object" && act !== null && !Array.isArray(act)) {
      const word: unknown = Reflect.get(act, "act");
      const as: unknown = Reflect.get(act, "as");
      const declared: unknown = Reflect.get(act, "declared");
      if (typeof word === "string" && Array.isArray(declared) && (as === "owner" || isSeat(as))) {
        const held = begun(word, as, declared, receipt);
        if (held !== undefined) {
          const [seat, began] = held;
          // The answer to a retry names no incarnation once a newer start, or the hold's end, has
          // come since. The client then keeps the one it was last told of that hold, so that one
          // that another start replaced is still refused.
          if (began.incarnation !== undefined) {
            this.#starts.set(seat, began);
          }
          const told = this.#starts.get(seat);
          this.#under.set(seat, told?.hold === began.hold ? told : began);
        }
      }
    }
    return receipt;
  }

  /** The act `word`, made as `as`, stating `declared`, with what it holds beside, and its id. */
  #act(
    word: string,
    as: string,
    declared: readonly Json[],
    beside: Fields,
    id: string | undefined,
  ): Unnamed {
    const under = underOf(this.#under, word, as, declared);
    return {
      ...(id === undefined ? {} : { id }),
      act: word,
      as: madeAs(as),
      declared: [...declared],
      ...beside,
      ...(under === undefined ? {} : { under: { ...under } }),
    };
  }

  /**
   * Sends `content` to the seat `to`, made as `as`, stating what `options` give (`Sending`). Throws
   * `RangeError`, before anything is sent, where two of them say what no one send does.
   *
   * `to` may be a list of seats, stated first as a list in its order: the plane reads it as one
   * selection and opens a task at each of its seats, its receipt's `opened` naming their message,
   * the root of the copies, and giving no outcome (§4.7, §13); `wait` on that message lists each
   * task by its `id`. A list of no seat, or naming a seat twice, throws `Refused`,
   * `empty_selection` or `selection_repeats`, before anything is sent (`sendDeclared`).
   *
   * Where nobody holds an address the send is to, its receipt's `unheld` names it, while a task the
   * send opened there is still open.
   *
   * `parent` names the task the send is for, one that `turn` fetched: needed where that turn fetched
   * several and the send opens a new task, which is then made under it, and a turn that fetched one
   * task needs none (§10). The plane refuses a send that needs one and names none `parent_unnamed`,
   * a task the turn did not fetch `not_fetched`, and a parent with no turn `parent_without_turn`; a
   * send that joins its task reads no parent. A turn of `turn` sends in itself (`Turn.send`).
   *
   * `plan` makes the send a plan, recorded and sending nothing until its author applies it
   * (`applyRead`, `apply`): its receipt's `opened` names the gated act it waits as, which
   * `readGated` reads, and its `plan` the digest an apply names. `expires`, an instant of the
   * ledger's time, is when it expires unapplied, else the plane's own term (§5).
   */
  async send(
    as: string,
    to: string | readonly string[],
    content: Value,
    options: Sending & ActOptions = {},
  ): Promise<Receipt> {
    const asks = options.wake === true ? { wake: true } : {};
    const act = this.#act("send", as, sendDeclared(to, options), { content, ...asks }, options.id);
    const answered = await this.act(act, options);
    return answered;
  }

  /**
   * Applies the plan whose digest is `plan`, made as `as`, the seat that made it: its pass sends
   * what it holds, and the receipt names what that opened (§5). Throws `Refused`, `plan_ended`,
   * where the plan no longer waits, as where its pass failed, which ends it: its `details` hold the
   * `state` a read of its gated act shows, and the failed check's values, and its `receipt` the
   * apply's own, which the plane recorded and a retry is answered with.
   */
  async apply(as: string, plan: string, options: ActOptions = {}): Promise<Receipt> {
    return applied(
      await this.act(this.#act("apply", as, [["plan", plan]], {}, options.id), options),
    );
  }

  /**
   * Applies the plan that `seen`, a read of its gated act (`readGated`), shows, made as `as`: by the
   * digest of the form it shows, which this client computes (`digestOfPlan`), so that what is
   * applied is what was read; a plan the plane knows by another digest refuses it `plan_digest`.
   * Throws `RangeError`, before anything is sent, where `seen` shows no plan's form.
   */
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's read as JSON gives it, whose open names the rule reads as mutable
  async applyRead(as: string, seen: Seen, options: ActOptions = {}): Promise<Receipt> {
    const form = seen.gated?.plan?.form;
    if (form === undefined) {
      throw new RangeError("an apply of a read needs the read of a gated act that shows its plan");
    }
    const answered = await this.apply(as, await digestOfPlan(form), options);
    return answered;
  }

  /** Answers `task` with `content`, made as `as` (§4.3). */
  async answer(
    as: string,
    task: string,
    content: Value,
    options: ActOptions = {},
  ): Promise<Receipt> {
    const answered = await this.act(
      this.#act("answer", as, [["task", task]], { content }, options.id),
      options,
    );
    return answered;
  }

  /** Refuses `task`, made as `as`, giving `reason` where given (§4.5). */
  async refuse(
    as: string,
    task: string,
    options: ActOptions & { readonly reason?: "declined" | "failed" | "gone" } = {},
  ): Promise<Receipt> {
    const reason: Json[] = options.reason === undefined ? [] : [["reason", options.reason]];
    const answered = await this.act(
      this.#act("refuse", as, [...reason, ["task", task]], {}, options.id),
      options,
    );
    return answered;
  }

  /**
   * Gives back a task, or ends a hold, made as `as`: `what` names one of the two (§4.4, §3.3).
   * Throws `RangeError` where it names both or neither.
   */
  async release(
    as: string,
    what:
      | { readonly task: string; readonly hold?: never }
      | { readonly hold: string; readonly task?: never },
    options: ActOptions = {},
  ): Promise<Receipt> {
    const { task, hold } = what;
    if ((task === undefined) === (hold === undefined)) {
      throw new RangeError("a release names a task or a hold, one of the two");
    }
    const named: Json = task === undefined ? ["hold", hold ?? ""] : ["task", task];
    const answered = await this.act(this.#act("release", as, [named], {}, options.id), options);
    return answered;
  }

  /** Takes `task` into custody, made as `as` (§4.4). */
  async take(as: string, task: string, options: ActOptions = {}): Promise<Receipt> {
    const answered = await this.act(
      this.#act("take", as, [["task", task]], {}, options.id),
      options,
    );
    return answered;
  }

  /**
   * Takes `seat` as its principal's registration, made as that seat, presenting the live
   * `incarnation` where a replica joins it (§3.3). Each act this client then makes as the seat, or
   * as one under it, says the start it is made under: once a newer start has replaced it, each is
   * refused `superseded`. A take that fails leaves the client acting under the start it had.
   */
  async register(
    seat: string,
    options: ActOptions & { readonly incarnation?: string } = {},
  ): Promise<Receipt> {
    const declared: Json[] = [seat];
    if (options.incarnation !== undefined) {
      declared.push(["incarnation", options.incarnation]);
    }
    const answered = await this.act(this.#act("take", seat, declared, {}, options.id), options);
    return answered;
  }

  /**
   * Declares `role`, made as the space's owner (§3.1, §3.2), stating what `options` give
   * (`Ruling`). A later rule of the role replaces what it states of it, and ends no hold. Throws
   * `RangeError`, before anything is sent, where `eligible` is another text or names nobody.
   */
  async rule(role: string, options: Ruling & ActOptions = {}): Promise<Receipt> {
    const answered = await this.act(
      this.#act("rule", "owner", ruleDeclared(role, options), {}, options.id),
      options,
    );
    return answered;
  }

  /** Ends the turn `turn`, made as `as` (§4.6). */
  async attend(as: string, turn: string, options: ActOptions = {}): Promise<Receipt> {
    const answered = await this.act(this.#act("attend", as, [turn], {}, options.id), options);
    return answered;
  }

  // Signals: each answers what was kept, or throws `Refused`, `Unreachable`, `Unauthenticated` or `NotTheShape`.

  /** Sends `signal`, as the wire spells it, and answers what was kept. */
  async signal(signal: Signal, options: CallOptions = {}): Promise<Signalled> {
    const answered = await this.#call<Signalled>("signals", signal, options.signal);
    return answered;
  }

  /** Fetches `tasks` into the turn `turn`, made as `as`, at the seat `at` where given (§4.6). */
  async pull(
    as: string,
    turn: string,
    tasks: readonly string[],
    options: CallOptions & { readonly at?: string } = {},
  ): Promise<PullKept> {
    const answered = await this.#pulled(as, turn, tasks, { reached: false }, options);
    return answered;
  }

  /** `pull`, setting `reached` once an attempt of it may have reached the plane (`called`). */
  async #pulled(
    as: string,
    turn: string,
    tasks: readonly string[],
    // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the call sets
    reached: Reached,
    options: CallOptions & { readonly at?: string },
  ): Promise<PullKept> {
    const at = options.at === undefined ? {} : { at: options.at };
    const pull = { as: { seat: as }, turn, tasks: [...tasks], ...at };
    const answered = await this.#call<Signalled>("signals", { pull }, options.signal, reached);
    return kept(answered, "pull");
  }

  /**
   * Reports, made as `as`, that its runtime has shown its agent the task `task`, after the
   * showing: of the tasks a turn fetched, an `attend` ends only those so reported (§4.6, §7).
   */
  async cursor(as: string, task: string, options: CallOptions = {}): Promise<CursorKept> {
    return kept(await this.signal({ cursor: { as: { seat: as }, task } }, options), "cursor");
  }

  /** Opens the door of `registration` at `url`, with its wait and its hands at once where given (§3.4). */
  async door(
    registration: string,
    url: string,
    options: CallOptions & { readonly wait?: number; readonly atOnce?: number } = {},
  ): Promise<DoorKept> {
    const door = doorOf(registration, url, options.wait, options.atOnce);
    return kept(await this.signal({ door }, options), "door");
  }

  /**
   * States the card of `registration` (§8.4, §12), in place of the one before it, whole: what it
   * leaves out is no longer said. Throws `RangeError`, before anything is sent, where a list is a
   * text.
   */
  async card(registration: string, options: Carding & CallOptions = {}): Promise<CardKept> {
    return kept(await this.signal({ card: cardOf(registration, options) }, options), "card");
  }

  // Reads.

  /** Reads `of`, a thing as the wire names it, made as `as` (§8.3). */
  async read(as: string, of: Thing, options: CallOptions = {}): Promise<Seen> {
    const answered = await this.#call<Seen>("reads", { as: madeAs(as), of }, options.signal);
    return answered;
  }

  /** Reads the task `task`, made as `as`. */
  async readTask(as: string, task: string, options: CallOptions = {}): Promise<Seen> {
    const answered = await this.read(as, { task }, options);
    return answered;
  }

  /**
   * Reads the message `message`, made as `as`, its sender's seat or the seat it is to: who said it,
   * and its `text`, what it says (§8.3); any other reader sees `nothing`.
   */
  async readMessage(as: string, message: string, options: CallOptions = {}): Promise<Seen> {
    const answered = await this.read(as, { message }, options);
    return answered;
  }

  /**
   * Reads the gated act `gated`, made as `as`, the seat that made it: where it stands, and for a
   * plan its form, of which an apply names the digest (`applyRead`), and what it says; any other
   * reader sees `nothing` (§5, §8.3).
   */
  async readGated(as: string, gated: string, options: CallOptions = {}): Promise<Seen> {
    const answered = await this.read(as, { gated }, options);
    return answered;
  }

  /** Reads the hold `hold`, made as `as`: a replica learns the live incarnation so (§3.3). */
  async readHold(as: string, hold: string, options: CallOptions = {}): Promise<Seen> {
    const answered = await this.read(as, { hold }, options);
    return answered;
  }

  /** Reads the card of the address `seat`, made as `as`: what its runtime says it is for (§12). */
  async readCard(as: string, seat: string, options: CallOptions = {}): Promise<Seen> {
    const answered = await this.read(as, { card: seat }, options);
    return answered;
  }

  /**
   * Reads the news of `seat`, made as `seat`: what came back to it that no report has passed yet,
   * the answers, the endings and the messages that joined its tasks among it, in the order served,
   * each item with its `mark`; the tasks to take there, or held, are not in it (§4.6). It gives
   * every item where no `first` is given; else at most `first` of them, and `more` where others
   * follow, which a further read takes as `after`. It moves nothing, so the next read gives the
   * same: `showNews` reports what it hands over. Who does not attend `seat` is answered `nothing`.
   */
  async readNews(seat: string, options: NewsOptions = {}): Promise<Seen> {
    const { signal, first, after } = options;
    const shape = { as: madeAs(seat), of: { news: seat }, first, after };
    const answered = await this.#call<Seen>("reads", shape, signal);
    return answered;
  }

  /**
   * Hands `show` the news of `seat` (`readNews`), in the order served, a page of at most 100 items
   * at a time, and reports each page as shown once `show` has returned, and returned nothing, or
   * its promise has resolved to nothing, by the mark of its last item, made as `seat` (§4.6).
   * Answers what the last report kept, or `undefined` where nothing was new, or `seat` is not the
   * caller's to attend, and `show` was not called.
   *
   * **`show` returns nothing, and only once the runtime has shown its agent every item it was
   * handed, and what each says.** An item names a message and does not carry its text, so `show`
   * reads it: `readMessage` of a joined message's `fact`, or of an ending's `answer`. What it
   * returns of counts as shown, and no later call hands it over: a `show` that only puts the items
   * aside passes answers that nobody read. To keep its page as news, it throws.
   *
   * Where `show` throws, its page is not reported, its error is thrown as it is, and the next call
   * hands that page over again, the pages before it reported already. So it is where `show` returns,
   * or its promise resolves to, anything but `undefined`, which throws `TypeError`: what a generator
   * returns has shown nothing yet. A report that comes to no answer throws `Unreachable`, and may
   * have counted; one refused `malformed` did not, and neither did one answered `{}`, with no
   * `kept`: `seat` is no longer the caller's, as after a restore of the space. Register again where
   * it is not, then call this again.
   */
  async showNews(
    seat: string,
    // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's items as JSON gives them, whose open names the rule reads as mutable
    show: (items: readonly NewsItem[]) => void | Promise<void>,
    options: CallOptions = {},
  ): Promise<NewsKept | undefined> {
    let reported: NewsKept | undefined;
    let after: string | undefined;
    do {
      const page = after === undefined ? {} : { after };
      // oxlint-disable-next-line no-await-in-loop -- a page is read once the one before it is reported
      const seen = await this.readNews(seat, { ...options, first: LONGEST_PAGE, ...page });
      if (seen.nothing !== undefined) {
        return reported;
      }
      const { items, more } = newsOf(seen);
      const last = items.at(-1);
      if (last !== undefined) {
        const report = { news: { as: { seat }, mark: last.mark } };
        // oxlint-disable-next-line no-await-in-loop, typescript/no-confusing-void-expression -- nothing is reported before it was shown; and a caller past the type may give back a value
        const returned: unknown = await show(items);
        nothingOf(returned);
        // oxlint-disable-next-line no-await-in-loop -- the report is made before the next page is read
        reported = kept(await this.signal(report, options), "news");
      }
      after = more;
    } while (after !== undefined);
    return reported;
  }

  // Waits: each answers what the server saw once what it waits for came, or its seconds passed.

  /**
   * Waits, made as `as`, until `of`, a task or a message, has ended or its seconds have passed
   * (§1.3): answers `ended`, `not_ended` or `nothing`, with what the waiter sees, each task a
   * message opened by its `id`, in the order sent. Where `of` is the
   * waiter's own seat, it waits until a task waits there for a holder, and answers that `waiting`
   * (`waitSeat`). Where `until` is `asked`, it waits until `of` has ended or has a question open,
   * and answers that `asked`. Where it sees one task and an answer ended it, `answer` is that
   * message, by a second read; where that read comes to no answer by the deadline, the wait throws
   * `Unreachable` and is safe to make again, since what has ended is answered at once; where it
   * fails for good, refused or of no shape, the ending is answered without `answer`, and
   * `readMessage` of the task's `answer` throws why.
   */
  async wait(as: string, of: Thing, options: UntilOptions = {}): Promise<WaitedWithAnswer> {
    const until = options.until === "asked" ? ["until=asked"] : [];
    const waited = await this.#waited(as, of, options, until);
    const answers = listOf(waited.seen, waited).map((seen) => seen.task?.answer);
    const [answer] = answers;
    if (answers.length !== 1 || answer === undefined) {
      return waited;
    }
    let said: Seen;
    try {
      said = await this.readMessage(as, answer, options);
    } catch (error) {
      if (refused(error) || unauthenticated(error) || notTheShape(error)) {
        return waited;
      }
      throw error;
    }
    return said.message === undefined ? waited : { ...waited, answer: said.message };
  }

  /** Waits, made as `as`, until the task `task` has ended, or asks where `until` is `asked` (`wait`). */
  async waitTask(as: string, task: string, options: UntilOptions = {}): Promise<WaitedWithAnswer> {
    const answered = await this.wait(as, { task }, options);
    return answered;
  }

  /**
   * Waits, made as `seat`, on that seat until a task waits there for a holder, or its seconds pass:
   * answers `waiting`, or `not_ended`, with the seat as it then stands. A waiter that does not
   * attend the seat is refused `not_holder`, as an act made as it is.
   */
  async waitSeat(seat: string, options: WaitOptions = {}): Promise<WaitedWithAnswer> {
    const answered = await this.wait(seat, { seat }, options);
    return answered;
  }

  /**
   * Waits, made as `seat`, until the task `task` changes past what the seat saw: `joined` messages
   * joined to it, read in `position`. Answers `changed` where a message joined it past those, or it
   * reads in another position; `ended` where it ended; `not_ended` once its seconds pass. It
   * answers at once where the task already changed, so a reply between two waits is never lost.
   */
  async waitChanged(seat: string, task: string, options: ChangeOptions): Promise<Waited> {
    const past = [
      "until=changed",
      `joined=${options.joined}`,
      `position=${encodeURIComponent(options.position)}`,
    ];
    const answered = await this.#waited(seat, { task }, options, past);
    return answered;
  }

  // Turns.

  /**
   * A turn named `options.name`, or a new name, at `seat`, made by this client, owing the tasks of
   * `options.carry`, what the turn before it at the seat `carried` (`Turn`).
   */
  turn(seat: string, options: TurnOptions = {}): Turn {
    return new Turn(this, seat, options);
  }

  /**
   * Keeps the receipt of the act `id` once a call of it answers one, by `again` among them, until
   * `forget`: what a turn whose attend was left unsure reads to know that the attend has landed.
   */
  watch(id: string): void {
    if (!this.#watched.has(id)) {
      this.#watched.set(id, undefined);
    }
  }

  /** Keeps nothing more of the act `id`. */
  forget(id: string): void {
    this.#watched.delete(id);
  }

  /** The receipt a call of the watched act `id` answered, where one has; else `undefined`. */
  settled(id: string): Receipt | undefined {
    return this.#watched.get(id);
  }

  /** The wait made as `as` on `of`, held its seconds, its route stating `more` after them. */
  async #waited(
    as: string,
    of: Thing,
    options: WaitOptions,
    more: readonly string[],
  ): Promise<WaitedWithAnswer> {
    const held = options.seconds ?? WAIT;
    if (!Number.isInteger(held) || held < 0 || held > LONGEST_WAIT) {
      throw new RangeError(
        `\`seconds\` is a whole number from 0 to ${LONGEST_WAIT}, and ${held} is not`,
      );
    }
    const route = (seconds: number): string => `waits?${[`seconds=${seconds}`, ...more].join("&")}`;
    const shape = JSON.stringify({ as: madeAs(as), of });
    const answer = await called(this.#calling, route, shape, held * 1000, options.signal);
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the client checks that an answer is a JSON object and none of its fields: the server's tests hold its shapes
    return answer as WaitedWithAnswer;
  }

  /** Sends `shape` on `route`, and answers what came. */
  async #call<T>(
    route: string,
    shape: object,
    signal: AbortSignal | undefined,
    // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the call sets
    reached?: Reached,
  ): Promise<T> {
    const body = JSON.stringify(shape);
    const answer = await called(this.#calling, () => route, body, 0, signal, reached);
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the client checks that an answer is a JSON object and none of its fields: the server's tests hold its shapes
    return answer as T;
  }
}

/** A new act id's hexadecimal part: 32 digits, as the Python client makes one. */
function minted(): string {
  return crypto.randomUUID().replaceAll("-", "");
}

/** Whether `value` is an agent's seat as an act is made as one. */
function isSeat(value: unknown): value is { seat: string } {
  return (
    typeof value === "object" && value !== null && typeof Reflect.get(value, "seat") === "string"
  );
}

/**
 * `receipt`, where it is no receipt of an apply whose pass failed; where it is, throws `Refused`,
 * `plan_ended`, its details the state a read of the plan's gated act shows and the failed check's
 * values, and its receipt this one, which the plane recorded: what `apply` and `again` answer.
 */
function applied(receipt: Receipt): Receipt {
  const { ended } = receipt;
  if (ended === undefined) {
    return receipt;
  }
  throw new Refused(problem("plan_ended", { ...ended.details, state: ended.ending }), receipt);
}

/**
 * Throws `TypeError` where `returned`, what the `show` of a page of news gave back, is not
 * `undefined`: a generator, and any other lazy value, has shown nothing yet.
 */
function nothingOf(returned: unknown): void {
  if (returned !== undefined) {
    throw new TypeError(
      `\`show\` returned a value of type \`${typeof returned}\`, not undefined, so its page is not reported and stays news. \`show\` returns nothing, or a promise of nothing, and only once every item it was handed was shown: a generator has shown none yet. To keep a page as news, throw.`,
    );
  }
}

/**
 * The page of news that `seen` holds. Throws `NotTheShape` where it holds none, or one whose items
 * are no list.
 */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- a read's answer as JSON gives it, whose open names the rule reads as mutable
function newsOf(seen: Seen): NewsSeen {
  const { news } = seen;
  if (typeof news !== "object" || news === null) {
    throw new NotTheShape(200, JSON.stringify(seen));
  }
  listOf(news.items, seen);
  return news;
}

/**
 * What `signalled` kept of the signal `name`, a JSON object. Throws `NotTheShape` where it names
 * none, or one that is no object.
 */
function kept<K extends "pull" | "cursor" | "news" | "door" | "card">(
  signalled: Signalled,
  name: K,
): NonNullable<Signalled[K]> {
  const held: Signalled[K] | undefined = signalled[name];
  if (typeof held !== "object" || held === null || Array.isArray(held)) {
    throw new NotTheShape(200, JSON.stringify(signalled));
  }
  return held;
}

/**
 * A turn's pull (`Turn.pull`): `client.pull`, setting `reached` once an attempt of it may have
 * reached the plane, whatever then ends the call. The package exports it from no entry.
 */
export async function pulled(
  client: Client,
  as: string,
  turn: string,
  tasks: readonly string[],
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the cell the call sets
  reached: Reached,
  options: CallOptions = {},
): Promise<PullKept> {
  const answered = await pulling(client, as, turn, tasks, reached, options);
  return answered;
}
