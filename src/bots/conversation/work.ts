// What a Bot is doing while it says nothing.

import type { Item, Tool, What } from "../backend";
import type { Talk } from "./talk";

// From how many seconds on it is said how long it takes.
const LONG = 3;

// To make the conversation shorter is none of Claude's tools, but shows as they do.
type Doing = Tool | { type: "compact" };

// What it is doing, `id` being another one for each thing, and since when. Without a
// tool, it thinks. `asked` is right after the user said something.
export type Work = { id: string; since: number | null; tool: Doing | null; asked: boolean };

export function workOf(talk: Talk, atWork: boolean, writes: boolean): Work | null {
  const { items, compacting, wentOn } = talk;
  if (writes || !atWork) return null;
  if (compacting !== null) {
    const id = `compacts-${compacting}`;
    return { id, since: time(compacting), tool: { type: "compact" }, asked: false };
  }
  // Not the time in which it waited.
  const from = (at: string | null) => {
    const began = time(at);
    return began && Math.max(began, wentOn);
  };
  const last: Item | undefined = items[items.length - 1];
  const isAsked = (what: What) => what.type === "said" || what.type === "told" || isRequest(what);
  const asked = last !== undefined && isAsked(last.what);
  for (let at = items.length - 1; at >= 0; at--) {
    const { id, at: since, what } = items[at];
    if (isAsked(what)) break;
    if (what.type === "step" && what.end === null) {
      return {
        id,
        since: from(since),
        tool: known(what.tool, items.slice(0, at)),
        asked: false,
      };
    }
  }
  const since = last?.what.type === "step" ? (last.what.end?.at ?? null) : (last?.at ?? null);
  return { id: `after-${last?.id ?? ""}`, since: from(since), tool: null, asked };
}

function isRequest(what: What): boolean {
  return what.type === "scheduled" || (what.type === "message" && what.did === "received");
}

// Claude Code writes over a file only once Claude has read it.
function known(tool: Tool, before: Item[]): Tool {
  if (tool.type !== "write") return tool;
  const { path } = tool;
  const isThere = before.some(({ what }) => {
    if (what.type !== "step" || what.end?.outcome !== "done") return false;
    return "path" in what.tool && what.tool.path === path;
  });
  return isThere ? { type: "edit", path } : tool;
}

export function time(at: string | null): number | null {
  const read = at === null ? NaN : Date.parse(at);
  return Number.isNaN(read) ? null : read;
}

// How much later than its time something began for that to be said, in milliseconds.
const LATE = 5 * 60 * 1000;

// When something of a schedule began, and which time it was for when it was late. `due` is on
// the clock of the user.
export function beganAt(at: string | null, due: string): string {
  const itsTime = new Date(due);
  const began = new Date(time(at) ?? itsTime);
  if (began.getTime() - itsTime.getTime() < LATE) return `${day(itsTime)} ${clock(itsTime)}`;
  const isSameDay = began.toDateString() === itsTime.toDateString();
  const missed = isSameDay ? clock(itsTime) : `${day(itsTime)} ${clock(itsTime)}`;
  return `${day(began)} ${clock(began)}（${missed} の分）`;
}

function day(of: Date): string {
  return `${of.getMonth() + 1}/${of.getDate()}`;
}

function clock(of: Date): string {
  return `${of.getHours()}:${`${of.getMinutes()}`.padStart(2, "0")}`;
}

// How long something took, or nothing when it was short.
export function duration(milliseconds: number): string | null {
  const seconds = Math.floor(milliseconds / 1000);
  if (seconds < LONG) return null;
  if (seconds < 60) return `${seconds}秒`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 10) return seconds % 60 === 0 ? `${minutes}分` : `${minutes}分${seconds % 60}秒`;
  if (minutes < 60) return `${minutes}分`;
  const hours = Math.floor(minutes / 60);
  return minutes % 60 === 0 ? `${hours}時間` : `${hours}時間${minutes % 60}分`;
}

// The same for a worker, whose seconds say nothing once it is minutes.
export function workedFor(milliseconds: number): string | null {
  return duration(milliseconds)?.replace(/分\d+秒$/, "分") ?? null;
}

// The name of something, or the first line of a command. `goesOn` when it has more lines,
// which the line says with a sign that is no part of the command.
export type Code = { code: string; goesOn?: boolean };

export function firstLine(command: string): Code {
  const [code, ...more] = command.trim().split("\n");
  return more.length > 0 ? { code, goesOn: true } : { code };
}

// What the line says: the part in `code` is the name of something, and the rest is
// around it.
export function saying(tool: Doing): Code & { rest: string } {
  switch (tool.type) {
    case "run":
      return { ...firstLine(tool.command), rest: "" };
    case "edit":
      return { code: fileName(tool.path), rest: "を編集しています" };
    case "write":
      return { code: fileName(tool.path), rest: "を作成しています" };
    case "note":
      return { code: "", rest: "メモを更新しています" };
    case "memory":
      return { code: "", rest: "メモリーを更新しています" };
    case "read":
      return { code: fileName(tool.path), rest: "を読み取っています" };
    case "search":
      return { code: tool.pattern, rest: "を検索しています" };
    case "searchWeb":
      return { code: tool.query, rest: "をウェブで検索しています" };
    case "fetch":
      return { code: siteOf(tool.url), rest: "を読み取っています" };
    case "compact":
      return { code: "", rest: "コンテキストを圧縮しています" };
    case "other":
      return { code: tool.name, rest: "" };
  }
}

export function fileName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

export function siteOf(address: string): string {
  try {
    return new URL(address).hostname;
  } catch {
    return address;
  }
}
