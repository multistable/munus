// SPDX-License-Identifier: Apache-2.0
/**
 * A runtime's turn at a seat (§4.6), and how it ends: an `attend` ends only what its caller saw.
 * The Python client's `turn.py`, line for line.
 *
 * A turn is opened by its first pull, which fetches tasks the runtime holds into it, and is ended
 * by `attend`, naming it, which completes each task the turn fetched that the cursor shows was
 * shown and that nothing else ended. Inside it the runtime answers, refuses or gives back what it
 * was shown, may take a task again, and sends messages of its own; `Turn` makes each act as the
 * turn's seat, and names the turn in each message it sends (§10).
 *
 * **What counts as shown.** A task counts as shown once a pull of the turn has returned it to the
 * caller, and only then: what `pull` answers, and what `end` hands back. The duty's own pulls
 * show nothing.
 *
 * **The duty before `attend`.** An `attend` may end any task its turn fetched, and the plane cannot
 * know which answers reached the runtime. So where a pull of the turn failed after an attempt of
 * it may have reached the plane, whatever then ended it (a refusal on a later attempt, a token
 * that could not be had, an answer of no shape, the caller's abort while the request was out), or
 * came to no answer, either of which may have fetched what it named, or the runtime took again a
 * task the turn had fetched, a take whose answer was lost counting as held, the turn pulls again
 * before it attends, naming each such task it has not seen end or given back. A pull that sent
 * nothing that may have reached the plane owes nothing, unless it came to no answer at all
 * (`Unreachable`). A duty's pull refused `not_held` is made again a task at a time, each refused
 * one given up; the duty is met once each is answered or given up, and once the turn has ended.
 *
 * **The end** (`end`): it meets the duty; where the duty's pulls list a task the turn holds that
 * its caller was never shown, it makes no cursor and no `attend`, and hands those tasks back, now
 * shown, for the caller to handle before it ends the turn again. What a duty's pull lists stays on
 * the turn until it is handed back, so an `end` that throws on a later pull loses none of it.
 * Otherwise it reports, then attends. A cursor is reported for each task the turn showed, in the
 * order shown, but for one it answered, refused or gave back itself, or may have, and has not taken
 * again; the attend then completes each task so reported that its seat still holds and has not
 * taken on. It may have where that act was left unsure (`Unsure`), and the task may be another's
 * since: only a take of it that lands has it reported again. The first report that comes to no
 * answer is the last, and the turn is attended all the same: the `attend` may then end less than it
 * would have, never more. A turn past its line, an hour from its first pull, is refused
 * `turn_ended`.
 *
 * **An attend left unsure.** An `attend` whose answers are lost throws `Unsure`, and the turn keeps
 * its retry: it ends by that attend alone, never by a new one. Its client watches that attend
 * (`Client.watch`): settled through the client's `again`, by the caller or by a further `end`, the
 * turn counts as ended, and a further `end` sends nothing. An attend another client sent again is
 * not in that record: the turn counts as ended at its next `end`, which sends it once more. Once
 * the turn has ended, its client keeps nothing of it.
 *
 * **Run with a body** (`run`), a turn whose body returns ends, throwing `UnseenTasks` where tasks
 * are handed back, the turn still open; one whose body throws neither pulls nor attends, and ends
 * unfinished at its line, so that a task its runtime cannot get through is counted towards being
 * set aside, never completed for an attention it did not get.
 *
 * **The carry** (`carried`). A task the turn showed may stay held once the turn has ended: one its
 * seat has taken on, one whose report came to no answer or was never made, and any, shown or still
 * owed, of a turn that passed its line. `carried` then gives the tasks that stay so: each the turn
 * showed or still owed, that it did not see end or give back, and that a read does not find closed.
 * The next turn at the seat takes it as its `carry` and owes each task to its duty, so that its end
 * pulls each again and hands it back, shown, before its cursors and `attend` can end it. A turn
 * that has not ended carries nothing.
 */

import type { Sending } from "./acts.ts";
import { pulled } from "./client.ts";
import type { ActOptions, CallOptions, Client } from "./client.ts";
import type { Value } from "./digest.ts";
import { NotTheShape, UnseenTasks, listOf, refused, unreachable, unsure } from "./errors.ts";
import type { Retry } from "./retry.ts";
import type { Receipt } from "./wire/receipt.ts";
import type { PullKept, Shown } from "./wire/signalled.ts";

/** How a turn is made: its name, a new one where none is given, and what it owes from the last. */
export interface TurnOptions {
  /** The turn's name; `t-` and 32 hexadecimal digits where none is given. */
  readonly name?: string;
  /** What the turn before it at the seat `carried`, owed to this turn's duty. */
  readonly carry?: readonly string[];
}

/**
 * A turn named `name` at `seat`, made by `client`, owing the tasks of `carry`: ended by `end`, or
 * as its body returns in `run`.
 */
export class Turn {
  readonly client: Client;
  readonly seat: string;
  readonly name: string;
  /** Each task the turn may have fetched: named by a pull answered, or that may have reached, or carried. */
  readonly #fetched: string[];
  /** Each task the duty names again before `attend`, in the order first owed, the carry first. */
  #owed: string[];
  /** Each task shown to the caller, by a pull's answer or by `end`, in the order shown. */
  readonly #shown: string[] = [];
  /** Each task the turn saw end, or gave back, by its own act. */
  readonly #left = new Set<string>();
  /**
   * Each task whose answer, refusal or give-back by the turn was left unsure, or that the turn gave
   * back and may not have taken again, until a take of it lands: the turn may hold it no more, and
   * reports it by no cursor.
   */
  readonly #doubted = new Set<string>();
  /** What the duty's pulls listed and `end` has not yet handed back, in the order listed. */
  #listed: Shown[] = [];
  /** Whether the turn has ended, by `attend` or at its line. */
  #ended = false;
  /** Whether a pull of the turn was answered, which opens it. */
  #opened = false;
  /** The retry of the turn's `attend` left unsure, until it is settled. */
  #attending: Retry | undefined;

  constructor(client: Client, seat: string, options: TurnOptions = {}) {
    this.client = client;
    this.seat = seat;
    this.name = options.name ?? `t-${crypto.randomUUID().replaceAll("-", "")}`;
    this.#fetched = [...(options.carry ?? [])];
    this.#owed = [...(options.carry ?? [])];
  }

  /**
   * Whether the turn has ended: by its attend's receipt, at its line, or by an attend left unsure
   * whose receipt its client has since had through `again`.
   */
  get ended(): boolean {
    const attending = this.#attending;
    if (
      !this.#ended &&
      attending !== undefined &&
      this.client.settled(attending.id) !== undefined
    ) {
      this.#over();
    }
    return this.#ended;
  }

  /**
   * Fetches `tasks`, held at the turn's seat, into the turn, and answers what it shows the caller.
   * A pull that fails after an attempt of it may have reached the plane, whatever ended it, or that
   * comes to no answer, may have fetched them, and is owed again before the turn attends; one that
   * sent nothing that may have reached owes nothing. Throws `NotTheShape` for an answer whose
   * `shown` is not a list of tasks, before the turn counts anything shown.
   */
  async pull(tasks: readonly string[], options: CallOptions = {}): Promise<PullKept> {
    const reached = { reached: false };
    let kept: PullKept;
    let shown: string[];
    try {
      kept = await pulled(this.client, this.seat, this.name, tasks, reached, options);
      shown = shownOf(kept);
    } catch (error) {
      if (reached.reached || unreachable(error)) {
        joined(this.#fetched, tasks);
        joined(this.#owed, tasks);
      }
      throw error;
    }
    joined(this.#fetched, tasks);
    this.#opened = true;
    this.#owed = this.#owed.filter((task) => !tasks.includes(task));
    joined(this.#shown, shown);
    return kept;
  }

  /**
   * Sends `content` to `to`, a seat or a list of seats, naming the turn by itself, and stating what
   * `options` give beside, as `Client.send` takes them. `parent` is the task the message is for, one
   * that the turn fetched: needed where the turn fetched several and the message opens a new task.
   * Where no pull of the turn has been answered yet, the send says `turn: none`, since such a turn
   * cannot be named, and the task it opens has no parent (§10).
   */
  async send(
    to: string | readonly string[],
    content: Value,
    options: Omit<Sending, "turn"> & ActOptions = {},
  ): Promise<Receipt> {
    const turn = this.#opened ? this.name : "none";
    const receipt = await this.client.send(this.seat, to, content, { ...options, turn });
    return receipt;
  }

  /** Answers `task` with `content`, which completes it. */
  async answer(task: string, content: Value, options: ActOptions = {}): Promise<Receipt> {
    const receipt = await this.#leaving(
      task,
      this.client.answer(this.seat, task, content, options),
    );
    return receipt;
  }

  /** Refuses `task`, giving `options.reason` where given. */
  async refuse(
    task: string,
    options: ActOptions & { readonly reason?: "declined" | "failed" | "gone" } = {},
  ): Promise<Receipt> {
    const receipt = await this.#leaving(task, this.client.refuse(this.seat, task, options));
    return receipt;
  }

  /** Gives `task` back to its seat, to be handed again. */
  async release(task: string, options: ActOptions = {}): Promise<Receipt> {
    const receipt = await this.#leaving(task, this.client.release(this.seat, { task }, options));
    return receipt;
  }

  /**
   * Takes `task` into custody, again where the turn may have fetched it: then it is owed to the
   * duty before `attend`, and so it is where the take was left unsure. A task the turn gave back
   * is its own again only by a take that lands: one left unsure may not have.
   */
  async take(task: string, options: ActOptions = {}): Promise<Receipt> {
    let receipt: Receipt;
    try {
      receipt = await this.client.take(this.seat, task, options);
    } catch (error) {
      if (unsure(error)) {
        if (this.#left.has(task)) {
          this.#doubted.add(task);
        }
        this.#holding(task);
      }
      throw error;
    }
    this.#doubted.delete(task);
    this.#holding(task);
    return receipt;
  }

  /**
   * Ends the turn: answers the tasks its duty found that the caller was never shown, the turn left
   * open, or nothing once it has attended, or found it was never opened. Refused `turn_ended` for a
   * turn past its line; throws `Unsure` where the attend's answers were lost, whose retry the turn
   * keeps: a further `end` sends that attend again, under its id, and none at all once settled.
   */
  async end(options: CallOptions = {}): Promise<Shown[]> {
    if (this.ended) {
      return [];
    }
    const attending = this.#attending;
    if (attending !== undefined) {
      return this.#attended(async () => {
        const receipt = await this.client.again(attending, options);
        return receipt;
      });
    }
    await this.#duty(options);
    const unseen = this.#listed.filter((shown) => !this.#shown.includes(shown.task));
    this.#listed = [];
    if (unseen.length > 0) {
      joined(
        this.#shown,
        unseen.map((shown) => shown.task),
      );
      return unseen;
    }
    const reported = this.#shown.filter(
      (task) => !this.#left.has(task) && !this.#doubted.has(task),
    );
    for (const task of reported) {
      try {
        // oxlint-disable-next-line no-await-in-loop -- the reports are made in the order shown
        await this.client.cursor(this.seat, task, options);
      } catch (error) {
        if (!unreachable(error)) {
          throw error;
        }
        break;
      }
    }
    return this.#attended(async () => {
      const receipt = await this.client.attend(this.seat, this.name, options);
      return receipt;
    });
  }

  /**
   * Runs `body` in the turn. Where it returns, ends the turn and answers what it returned; throws
   * `UnseenTasks` where the end hands back tasks, the turn still open. Where it throws, that error
   * is thrown as it came, and the turn neither pulls nor attends: it ends unfinished at its line.
   */
  async run<T>(body: (turn: Turn) => Promise<T>): Promise<T> {
    const value = await body(this);
    const unseen = await this.end();
    if (unseen.length > 0) {
      throw new UnseenTasks(this, unseen);
    }
    return value;
  }

  /**
   * The tasks that stay held once the turn has ended, for the next turn at the seat to take as its
   * `carry`: each the turn showed or still owed, that it did not see end or give back, and that a
   * read does not find closed, a task whose read comes to no answer, or is refused, staying. A turn
   * that has not ended carries nothing.
   */
  async carried(options: CallOptions = {}): Promise<string[]> {
    if (!this.ended) {
      return [];
    }
    const staying: string[] = [];
    for (const task of [...this.#shown, ...this.#owed]) {
      if (this.#left.has(task) || staying.includes(task)) {
        continue;
      }
      try {
        // oxlint-disable-next-line no-await-in-loop -- each task is read in turn
        const seen = await this.client.readTask(this.seat, task, options);
        if (seen.task?.position !== "closed") {
          staying.push(task);
        }
      } catch (error) {
        if (!unreachable(error) && !refused(error)) {
          throw error;
        }
        staying.push(task);
      }
    }
    return staying;
  }

  /** Notes that the turn holds `task` again: owed to the duty where the turn may have fetched it. */
  #holding(task: string): void {
    this.#left.delete(task);
    if (this.#fetched.includes(task)) {
      joined(this.#owed, [task]);
    }
  }

  /**
   * Awaits `act`, and notes that `task` has ended, or was given back, by it; or, where the act was
   * left unsure, that it may have.
   */
  async #leaving(task: string, act: Promise<Receipt>): Promise<Receipt> {
    let receipt: Receipt;
    try {
      receipt = await act;
    } catch (error) {
      if (unsure(error)) {
        this.#doubted.add(task);
      }
      throw error;
    }
    this.#left.add(task);
    return receipt;
  }

  /**
   * Ends the turn by `attend`: the turn's attend, or its retry. One left unsure keeps its retry; a
   * turn that no pull opened, which the plane does not know, ends with nothing to attend, and an
   * opened one that the plane does not know is refused.
   */
  async #attended(attend: () => Promise<Receipt>): Promise<Shown[]> {
    try {
      await attend();
    } catch (error) {
      if (unsure(error)) {
        this.#attending = error.retry;
        this.client.watch(error.retry.id);
        throw error;
      }
      if (refused(error, "turn_ended")) {
        this.#over();
        throw error;
      }
      if (!refused(error, "no_such_turn") || this.#opened) {
        throw error;
      }
    }
    this.#over();
    return [];
  }

  /** Notes that the turn has ended, its client keeping nothing more of its attend. */
  #over(): void {
    this.#ended = true;
    if (this.#attending !== undefined) {
      this.client.forget(this.#attending.id);
      this.#attending = undefined;
    }
  }

  /**
   * Meets the duty before `attend`, keeping what its pulls list on the turn, each task once, until
   * `end` hands it back: so a pull that throws loses nothing an earlier one listed. Once the turn
   * has ended it keeps nothing, and its `attend` tells.
   */
  async #duty(options: CallOptions): Promise<void> {
    let alone = false;
    for (;;) {
      const due = this.#owed.filter((task) => !this.#left.has(task));
      if (due.length === 0) {
        return;
      }
      const named = alone ? due.slice(0, 1) : due;
      let kept: PullKept;
      try {
        // oxlint-disable-next-line no-await-in-loop -- the duty's pulls are made one after another
        kept = await this.client.pull(this.seat, this.name, named, options);
        this.#opened = true;
      } catch (error) {
        if (refused(error, "not_held")) {
          if (alone) {
            this.#owed = this.#owed.filter((task) => task !== named[0]);
          }
          alone = true;
          continue;
        }
        if (refused(error, "turn_ended")) {
          this.#listed = [];
          return;
        }
        throw error;
      }
      this.#owed = this.#owed.filter((task) => !named.includes(task));
      for (const shown of listOf(kept.shown, { pull: kept })) {
        if (this.#listed.every((seen) => seen.task !== shown.task)) {
          this.#listed.push(shown);
        }
      }
    }
  }
}

/** The task of each that `kept` shows; throws `NotTheShape` where it shows no list of tasks. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the wire's shape as JSON gives it
function shownOf(kept: PullKept): string[] {
  return listOf(kept.shown, { pull: kept }).map((each: unknown) => {
    const task: unknown =
      typeof each === "object" && each !== null ? Reflect.get(each, "task") : undefined;
    if (typeof task !== "string") {
      throw new NotTheShape(200, JSON.stringify({ pull: kept }));
    }
    return task;
  });
}

/** Adds each of `tasks` to `into` that it does not hold, in order. */
// oxlint-disable-next-line typescript/prefer-readonly-parameter-types -- the list it adds to
function joined(into: string[], tasks: readonly string[]): void {
  for (const task of tasks) {
    if (!into.includes(task)) {
      into.push(task);
    }
  }
}
