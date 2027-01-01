// What a Bot did between two things that were said, which is one line until it is opened.
// Nothing here draws or asks anything.

import { decided } from "../asking/asks";
import type { End, Hunk, Item, OfBot, OfSchedule, Output, Passed, Tool, What } from "../backend";
import { named as withSpace } from "../who";
import { type Code, fileName, firstLine, siteOf, time } from "./work";

// One that has ended.
export type Step = Item & { what: Extract<What, { type: "step" }> & { end: End } };

// The conversation as it is drawn. `id` stays the same while more steps end.
export type Drawn =
  | { type: "item"; id: string; item: Item }
  | { type: "steps"; id: string; steps: Step[] };

export function partsOf(items: Item[]): Drawn[] {
  const parts: Drawn[] = [];
  for (const item of items) {
    if (item.what.type !== "step" || decided(item.what) !== null) {
      parts.push({ type: "item", id: item.id, item });
      continue;
    }
    let last = parts[parts.length - 1];
    if (last?.type !== "steps") parts.push((last = { type: "steps", id: item.id, steps: [] }));
    if (didSomething(item)) last.steps.push(item);
  }
  return parts.filter((part) => part.type === "item" || part.steps.length > 0);
}

function didSomething(item: Item): item is Step {
  if (item.what.type !== "step" || item.what.end === null) return false;
  const { outcome } = item.what.end;
  // A command can have done a part of it before it was stopped.
  if (outcome === "stopped") return item.what.tool.type === "run";
  return outcome === "done" || outcome === "failed";
}

// Words, where the name of something is `code`.
export type Words = (Code | { text: string })[];

// What happened with a worker.
export function ofWorker(title: string, says: string): Words {
  return [{ text: "「" }, { text: title }, { text: `」のワーカー${says}` }];
}

// What was done with a Bot.
export function ofBot({ name, before, created }: OfBot): Words {
  const words = (...texts: string[]) => texts.map((text) => ({ text }));
  if (created) return words("Bot「", name, "」を作成しました");
  if (before === null) return words("Bot「", name, "」を更新しました");
  return words("Bot「", before, "」の名前を「", name, "」に変更しました");
}

const PUT = { created: "作成", changed: "更新", deleted: "削除" };

// What the Bot did with a schedule.
export function ofSchedule({ name, before, did }: OfSchedule): Words {
  const words = (...texts: string[]) => texts.map((text) => ({ text }));
  if (before === null) return words("スケジュール「", name, `」を${PUT[did]}しました`);
  return words("スケジュール「", before, "」の名前を「", name, "」に変更しました");
}

// That the Bot began with something as its time came.
export function ofScheduled(name: string): Words {
  return [{ text: withSpace(name) }, { text: "を開始しました" }];
}

// What the conversation has a line for. That no reply comes is for the Bot alone.
export type Shown = Exclude<Passed["did"], "ended">;

const PASSED: Record<Shown, string> = {
  sent: "にメッセージを送信しました",
  replied: "に返事を送信しました",
  received: "からメッセージが届きました",
  gotReply: "から返事が届きました",
};

// What went between the Bot, or a worker, and the Bot with this name.
export function ofMessage(name: string, did: Shown): Words {
  return [{ text: withSpace(name) }, { text: PASSED[did] }];
}

type Verb = { and: string; done: string };
const EDIT = { and: "を編集し", done: "を編集しました" };
const CREATE = { and: "を作成し", done: "を作成しました" };
const UPDATE = { and: "を更新し", done: "を更新しました" };
const RUN = { and: "を実行し", done: "を実行しました" };
const READ = { and: "を読み取り", done: "を読み取りました" };
const SEARCH = { and: "を検索し", done: "を検索しました" };
const SEARCH_WEB = { and: "をウェブで検索し", done: "をウェブで検索しました" };
const SEARCHES = { and: "検索し", done: "検索しました" };
const USE = { and: "を使用し", done: "を使用しました" };

// Of which file it is in matters only below a line that has several.
const KEPT = { note: "メモ", memory: "メモリー" };

// What all of them did together. What was only read goes unsaid where something changed.
export function title(steps: Step[]): Words {
  if (steps.length === 1) return titleOfOne(steps[0], steps);
  const tools = steps.map(({ what }) => what.tool);
  const said: { what: Words; verb: Verb }[] = [];
  const say = (names: string[], many: string, verb: Verb) => {
    if (names.length === 1) said.push({ what: [{ code: names[0] }], verb });
    else if (names.length > 1) said.push({ what: [{ text: `${names.length}${many}` }], verb });
  };

  const files = (type: (tool: Tool) => boolean) => {
    const paths = tools.flatMap((tool) => ("path" in tool && type(tool) ? [tool.path] : []));
    return distinct(paths).map((path) => named(path, steps));
  };
  const edited = files(isEdit);
  const runs = tools.filter(({ type }) => type === "run").length;
  say(edited, "件のファイル", EDIT);
  if (runs > 0) said.push({ what: [{ text: `${runs}件のコマンド` }], verb: RUN });
  for (const [type, name] of Object.entries(KEPT)) {
    if (tools.some((tool) => tool.type === type))
      said.push({ what: [{ text: name }], verb: UPDATE });
  }
  if (said.length === 0) {
    const fetched = distinct(tools.flatMap((tool) => (tool.type === "fetch" ? [tool.url] : [])));
    say(
      files(({ type }) => type === "read"),
      "件のファイル",
      READ,
    );
    say(fetched.map(siteOf), "件のページ", READ);
    const searches = tools.filter(isSearch);
    if (searches.length === 1) said.push(searched(searches[0]));
    else if (searches.length > 1) {
      said.push({ what: [{ text: `${searches.length}回` }], verb: SEARCHES });
    }
    const others = tools.flatMap((tool) => (tool.type === "other" ? [tool.name] : []));
    say(others, "件のツール", USE);
  }

  const words = said.flatMap(({ what, verb }, at) => {
    const end = at < said.length - 1 ? `${verb.and}、` : verb.done;
    return [...what, { text: end }];
  });
  return joined(words);
}

// There is room between two parts, which no text has inside it.
function joined(words: Words): Words {
  const parts: Words = [];
  for (const word of words) {
    const last = parts[parts.length - 1];
    if (last && "text" in last && "text" in word) {
      parts[parts.length - 1] = { text: last.text + word.text };
    } else parts.push(word);
  }
  return parts;
}

// What one of `all` did. Files of the same name are told apart by their folder.
export function titleOfOne({ what: { tool, end } }: Step, all: Step[]): Words {
  const done = (code: string, { done }: Verb): Words => [{ code }, { text: done }];
  switch (tool.type) {
    case "run":
      return [firstLine(tool.command)];
    case "note":
    case "memory":
      if (all.filter(({ what }) => what.tool.type === tool.type).length <= 1) {
        return [{ text: KEPT[tool.type] + UPDATE.done }];
      }
      return done(named(tool.path, all), end.created ? CREATE : EDIT);
    case "write":
    case "edit":
      return done(named(tool.path, all), end.created ? CREATE : EDIT);
    case "read":
      return done(named(tool.path, all), READ);
    case "fetch":
      return done(siteOf(tool.url), READ);
    case "search":
    case "searchWeb": {
      const { what, verb } = searched(tool);
      return [...what, { text: verb.done }];
    }
    case "other":
      return [{ code: tool.name }];
  }
}

type Search = Extract<Tool, { type: "search" | "searchWeb" }>;

function searched(tool: Search): { what: Words; verb: Verb } {
  return tool.type === "search"
    ? { what: [{ code: tool.pattern }], verb: SEARCH }
    : { what: [{ code: tool.query }], verb: SEARCH_WEB };
}

function isSearch(tool: Tool): tool is Search {
  return tool.type === "search" || tool.type === "searchWeb";
}

function isEdit(tool: Tool): boolean {
  return tool.type === "edit" || tool.type === "write";
}

function named(path: string, all: Step[]): string {
  const others = all.flatMap(({ what: { tool } }) => {
    return "path" in tool && tool.path !== path ? [tool.path] : [];
  });
  let name = fileName(path);
  while (name !== path && others.some((other) => `/${other}`.endsWith(`/${name}`))) {
    name = path
      .split("/")
      .slice(-name.split("/").length - 1)
      .join("/");
  }
  return name;
}

function distinct(names: string[]): string[] {
  return [...new Set(names)];
}

export function counts(steps: Step[]): { added: number; removed: number; failed: number } {
  let [added, removed, failed] = [0, 0, 0];
  for (const { what } of steps) {
    added += what.end.added;
    removed += what.end.removed;
    if (what.end.outcome === "failed") failed += 1;
  }
  return { added, removed, failed };
}

// How long they took from the start of the first to the end of the last, in milliseconds.
export function took(steps: Step[]): number | null {
  const known = (times: (number | null)[]) => times.filter((time) => time !== null);
  const from = known(steps.map(({ at }) => time(at)));
  const to = known(steps.map(({ what }) => time(what.end.at)));
  if (from.length === 0 || to.length === 0) return null;
  return Math.max(...to) - Math.min(...from);
}

// What is open, by the IDs of the steps. A line of several is open when one of them is
// in `together`, as others can come before and after it. In `alone` is what came out, or
// nothing for a command that has only itself to show.
export type Opened = {
  together: ReadonlySet<string>;
  alone: ReadonlyMap<string, Output | null>;
};
export const NOTHING_OPEN: Opened = { together: new Set(), alone: new Map() };

export function isOpen(opened: Opened, steps: Step[]): boolean {
  return steps.some(({ id }) => opened.together.has(id));
}

export function toggled(opened: Opened, steps: Step[]): Opened {
  const together = new Set(opened.together);
  if (isOpen(opened, steps)) steps.forEach(({ id }) => together.delete(id));
  else together.add(steps[0].id);
  return { ...opened, together };
}

export function openedOne({ together, alone }: Opened, id: string, output: Output | null): Opened {
  // It stays open when it was alone and becomes one of several.
  return { together: new Set(together).add(id), alone: new Map(alone).set(id, output) };
}

export function closedOne(opened: Opened, steps: Step[], id: string): Opened {
  const alone = new Map(opened.alone);
  alone.delete(id);
  return steps.length === 1 ? toggled({ ...opened, alone }, steps) : { ...opened, alone };
}

type Row = { number: number; sign: string; text: string };

// A line that is no more has the number it had, and any other the one it has now.
export function linesOf({ oldStart, newStart, lines }: Hunk): Row[] {
  let [before, after] = [oldStart, newStart];
  const rows: Row[] = [];
  for (const line of lines) {
    const [sign, text] = [line[0], line.slice(1)];
    // It says that the file ends without a line break.
    if (sign === "\\") continue;
    rows.push({ number: sign === "-" ? before : after, sign, text });
    if (sign !== "+") before += 1;
    if (sign !== "-") after += 1;
  }
  return rows;
}
