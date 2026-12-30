// The conversation that is open, as it is after each thing Rust tells of it. Nothing
// here draws or asks anything.

import type {
  Awaited,
  Change,
  Item,
  Known,
  News,
  Runs,
  State,
  Trouble,
  Waiting,
  WorkerAsks,
} from "../backend";

export type Talk = {
  bot: string;
  // Of a worker, and none for a Bot.
  title: string | null;
  items: Item[];
  // What came so far of the answer that is on its way, which is below all items.
  writing: string;
  // How many answers began to arrive since it was opened, and the item that the last one
  // became, if it did.
  answers: number;
  arrived: string | null;
  // Which of those answers an item was.
  came: Record<string, number>;
  // Since when Claude Code makes the conversation shorter, if it does.
  compacting: string | null;
  state: State;
  queue: Waiting[];
  // Why hooks of the user held back what is in the box to write in again.
  held: string[] | null;
  runs: Runs;
  // How often there was something else to offer after a slash.
  offers: number;
  // What its workers wait for, the newest first.
  asking: WorkerAsks[];
  // The workers that it ever had.
  known: Known[];
  // What it waits for other Bots to reply to.
  awaits: Awaited[];
  // Whether there is nothing before the first item.
  whole: boolean;
  // When it last went on, in milliseconds, after it waited for an answer or the
  // conversation was made shorter.
  wentOn: number;
};

// None until Rust told all of the one that was opened.
export function told(talk: Talk | null, open: string | null, news: News): Talk | null {
  if (news.bot !== open || news.type === "row") return talk;
  if (news.type === "opened") {
    const { above, whole } = aboveOf(talk, news.bot, news.value.items);
    const items = [...above, ...news.value.items];
    const opened = { bot: news.bot, ...news.value, items, offers: 0, whole, wentOn: 0 };
    // The same one can be opened again while an answer still comes in sight.
    const { answers, arrived, came } =
      talk?.bot === news.bot ? talk : { answers: 0, arrived: null, came: {} };
    const goesOn = talk !== null && talk.writing !== "" && opened.writing.startsWith(talk.writing);
    const begins = opened.writing !== "" && !goesOn;
    return {
      ...opened,
      answers: begins ? answers + 1 : answers,
      arrived: begins ? null : arrived,
      came,
    };
  }
  if (talk?.bot !== news.bot) return talk;
  if (news.type === "now") {
    const wentOn = talk.state.type === "asks" ? Date.now() : talk.wentOn;
    return { ...talk, state: news.value, wentOn };
  }
  if (news.type === "queue") return { ...talk, queue: news.value };
  if (news.type === "held") return { ...talk, held: news.value };
  if (news.type === "runs") return { ...talk, runs: news.value };
  if (news.type === "commands") return { ...talk, offers: talk.offers + 1 };
  if (news.type === "asking") return { ...talk, asking: news.value };
  if (news.type === "known") return { ...talk, known: news.value };
  if (news.type === "awaits") return { ...talk, awaits: news.value };
  if (news.type === "changed") return withChanges(talk, news.value);
  return talk;
}

// What is there already above the first of the `last` items, which are all that Rust tells of
// when the same one is opened again.
function aboveOf(talk: Talk | null, bot: string, last: Item[]): { above: Item[]; whole: boolean } {
  const at = talk?.bot === bot ? talk.items.findIndex(({ id }) => id === last[0]?.id) : -1;
  return talk && at >= 0
    ? { above: talk.items.slice(0, at), whole: talk.whole }
    : { above: [], whole: false };
}

function withChanges(talk: Talk, changes: Change[]): Talk {
  return changes.reduce((talk, change, at) => {
    const now = changed(talk, change);
    // What the user had to do goes in between, as when they had to sign in.
    const before = changes
      .slice(0, at)
      .filter(({ type }) => type !== "remove")
      .pop();
    if (change.type !== "add" || before?.type !== "written") return now;
    // One that was stopped does not go on to come in sight.
    const { id, what } = change.value.item;
    if (what.type !== "answer" || what.cut) return now;
    return { ...now, arrived: id, came: { ...now.came, [id]: now.answers } };
  }, talk);
}

function changed(talk: Talk, change: Change): Talk {
  const { items } = talk;
  switch (change.type) {
    case "add": {
      const { item, before } = change.value;
      const at = before === null ? -1 : items.findIndex(({ id }) => id === before);
      if (at < 0) return { ...talk, items: [...items, item] };
      return { ...talk, items: [...items.slice(0, at), item, ...items.slice(at)] };
    }
    case "replace": {
      const now = change.value;
      return { ...talk, items: items.map((item) => (item.id === now.id ? now : item)) };
    }
    case "remove":
      return { ...talk, items: items.filter(({ id }) => id !== change.value) };
    case "writes":
      if (talk.writing !== "") return { ...talk, writing: talk.writing + change.value };
      return { ...talk, writing: change.value, answers: talk.answers + 1, arrived: null };
    case "written":
      return { ...talk, writing: "" };
    case "compacts": {
      const wentOn = change.value === null ? Date.now() : talk.wentOn;
      return { ...talk, compacting: change.value, wentOn };
    }
  }
}

// With the items that come before the one with the ID `before`, if that is still the
// first one: the conversation can have been opened anew since they were asked for.
export function withEarlier(
  talk: Talk | null,
  bot: string,
  before: string,
  earlier: Item[],
): Talk | null {
  if (talk?.bot !== bot || talk.items[0]?.id !== before) return talk;
  return { ...talk, items: [...earlier, ...talk.items], whole: earlier.length === 0 };
}

// What stands in the place of an answer in a form that Hako does not know.
export const UNKNOWN = "Hako が対応していない形式の返答です";

export function lastAnswer(items: Item[]): string {
  for (let at = items.length - 1; at >= 0; at--) {
    const { what } = items[at];
    if (what.type === "answer") return what.text;
    if (what.type === "unknown") return UNKNOWN;
  }
  return "";
}

// Each thing that was said to the user, by a name that stays the same as it goes on: an answer,
// what went wrong, that a worker is done, and what waits for an answer. Not what a Bot does or
// the user said. `writes` is the answer that comes in sight, and `asked` the question of the Bot
// that shows, if there are.
export function saidIn(
  { items, came, state, asking }: Pick<Talk, "items" | "came" | "state" | "asking">,
  writes: number | null,
  asked: string | null,
): Set<string> {
  const ofAnswer = (answer: number) => `answer-${answer}`;
  const said = items.filter(isSaid).map(({ id }) => (id in came ? ofAnswer(came[id]) : id));
  if (writes !== null) said.push(ofAnswer(writes));
  if (state.type === "failed") said.push("failed");
  const waits = asking.map(({ question }) => question.id);
  if (asked !== null) waits.push(asked);
  return new Set([...said, ...waits.map((id) => `asks-${id}`)]);
}

function isSaid({ what }: Item): boolean {
  // The rest of one that was cut does not come.
  if (what.type === "answer") return !what.cut;
  if (what.type === "worker") return what.did === "finished";
  return ["printed", "unknown", "trouble"].includes(what.type);
}

// The last one but for what came from the workers, other Bots and schedules, which can be at any
// time.
export function lastItem(items: Item[]): Item | undefined {
  let at = items.length - 1;
  while (at >= 0 && isAside(items[at])) at--;
  return items[at];
}

function isAside({ what }: Item): boolean {
  if (what.type === "scheduled") return true;
  if (what.type === "message") return ["received", "gotReply", "ended"].includes(what.did);
  return what.type === "worker" && ["done", "failed", "notAllowed"].includes(what.did);
}

// What came in the place of an answer, when that is the last thing there is.
export function lastTrouble(items: Item[]): Trouble | null {
  const what = lastItem(items)?.what;
  return what?.type === "trouble" ? what : null;
}
