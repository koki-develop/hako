// What a Bot did between two things that were said, which is one line until it is opened.
// Nothing here draws or asks anything.

import type { End, Hunk, Item, Tool, What } from "./backend";
import { fileName, siteOf, time } from "./work";

// One that has ended.
export type Step = Item & { what: Extract<What, { type: "step" }> & { end: End } };

// The conversation as it is drawn.
export type Drawn = { type: "item"; item: Item } | { type: "steps"; steps: Step[] };

export function partsOf(items: Item[]): Drawn[] {
  const parts: Drawn[] = [];
  for (const item of items) {
    if (item.what.type !== "step") {
      parts.push({ type: "item", item });
      continue;
    }
    // One that goes on is in a line of its own, and the others did nothing.
    const { end } = item.what;
    if (end === null || end.outcome === "refused" || end.outcome === "notRun") continue;
    const last = parts[parts.length - 1];
    if (last?.type === "steps") last.steps.push(item as Step);
    else parts.push({ type: "steps", steps: [item as Step] });
  }
  return parts;
}

// Words, where the name of something is `code`.
export type Words = ({ code: string } | { text: string })[];

type Verb = { and: string; done: string };
const EDIT = { and: "を編集し", done: "を編集しました" };
const RUN = { and: "を実行し", done: "を実行しました" };
const READ = { and: "を読み取り", done: "を読み取りました" };
const SEARCH = { and: "を検索し", done: "を検索しました" };
const SEARCH_WEB = { and: "をウェブで検索し", done: "をウェブで検索しました" };
const SEARCHES = { and: "検索し", done: "検索しました" };
const USE = { and: "を使用し", done: "を使用しました" };

// What all of them did together. What was only read goes unsaid where something changed.
export function title(steps: Step[]): Words {
  if (steps.length === 1) return titleOfOne(steps[0], steps);
  const tools = steps.map(({ what }) => what.tool);
  const said: { what: Words; verb: Verb }[] = [];
  const say = (names: string[], many: string, verb: Verb) => {
    if (names.length === 1) said.push({ what: [{ code: names[0] }], verb });
    else if (names.length > 1) said.push({ what: [{ text: `${names.length}${many}` }], verb });
  };

  const edited = distinct(tools.flatMap((tool) => (isEdit(tool) ? [tool.path] : [])));
  const runs = tools.filter(({ type }) => type === "run").length;
  say(edited.map(fileName), "件のファイル", EDIT);
  if (runs > 0) said.push({ what: [{ text: `${runs}件のコマンド` }], verb: RUN });
  if (said.length === 0) {
    const read = distinct(tools.flatMap((tool) => (tool.type === "read" ? [tool.path] : [])));
    const fetched = distinct(tools.flatMap((tool) => (tool.type === "fetch" ? [tool.url] : [])));
    say(read.map(fileName), "件のファイル", READ);
    say(fetched.map(siteOf), "件のページ", READ);
    const searches = tools.filter(isSearch);
    if (searches.length === 1) said.push(searched(searches[0]));
    else if (searches.length > 1) {
      said.push({ what: [{ text: `${searches.length}回` }], verb: SEARCHES });
    }
    const others = tools.flatMap((tool) => (tool.type === "other" ? [tool.name] : []));
    say(others, "件のツール", USE);
  }

  return said.flatMap(({ what, verb }, at) => {
    const end = at < said.length - 1 ? `${verb.and}、` : verb.done;
    return [...what, { text: end }];
  });
}

// What one of `all` did. Files of the same name are told apart by their folder.
export function titleOfOne({ what: { tool, end } }: Step, all: Step[]): Words {
  const done = (code: string, { done }: Verb): Words => [{ code }, { text: done }];
  switch (tool.type) {
    case "run":
      return [{ code: tool.command.trim().split("\n")[0] }];
    case "write":
      if (end.created) return [{ code: named(tool.path, all) }, { text: "を作成しました" }];
      return done(named(tool.path, all), EDIT);
    case "edit":
      return done(named(tool.path, all), EDIT);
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

function isEdit(tool: Tool): tool is Extract<Tool, { type: "edit" | "write" }> {
  return tool.type === "edit" || tool.type === "write";
}

function named(path: string, all: Step[]): string {
  const name = fileName(path);
  const hasTwin = all.some(({ what: { tool } }) => {
    return "path" in tool && tool.path !== path && fileName(tool.path) === name;
  });
  return hasTwin ? path.split("/").slice(-2).join("/") : name;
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
// in `together`, as others can come before and after it.
export type Opened = { together: ReadonlySet<string>; alone: ReadonlySet<string> };
export const NOTHING_OPEN: Opened = { together: new Set(), alone: new Set() };

export function toggled(opened: Opened, steps: Step[]): Opened {
  const together = new Set(opened.together);
  const open = steps.filter(({ id }) => together.has(id));
  if (open.length > 0) open.forEach(({ id }) => together.delete(id));
  else together.add(steps[0].id);
  return { ...opened, together };
}

export function toggledOne(opened: Opened, steps: Step[], id: string): Opened {
  const willOpen = !opened.alone.has(id);
  return {
    alone: changed(opened.alone, id, willOpen),
    // One alone stays open when it becomes one of several.
    together: steps.length === 1 ? changed(opened.together, id, willOpen) : opened.together,
  };
}

function changed(ids: ReadonlySet<string>, id: string, has: boolean): ReadonlySet<string> {
  const changed = new Set(ids);
  if (has) changed.add(id);
  else changed.delete(id);
  return changed;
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
