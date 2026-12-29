// What a Bot asks before it goes on, in words. Nothing here draws or asks anything.

import type { Became, OfServer, Question, Tool, Wanted, What } from "../backend";
import type { Words } from "../conversation/past";
import { fileName, firstLine } from "../conversation/work";

// How long nothing answers a question after it came, in milliseconds: the user can have
// meant what was there before it.
export const NEW = 500;

// A space goes only between Japanese and what is not.
export function named(name: string): string {
  return /[!-~]$/.test(name) ? `${name} ` : name;
}

// Which MCP server asks, and what for.
export function fromServer(server: string, wanted: Wanted): string {
  const what = { answer: "質問", confirmation: "確認", visit: "リンク" }[wanted];
  return `MCP サーバー「${server}」からの${what}`;
}

// The same for a question that waits. None is of Claude Code.
export function serverOf({ shown }: Question): string | null {
  if (shown.type === "link") return fromServer(shown.server, "visit");
  if (shown.type !== "form") return null;
  return fromServer(shown.server, shown.fields.length > 0 ? "answer" : "confirmation");
}

// All of a question, for VoiceOver.
export function wholeOf(question: Question): string {
  const from = serverOf(question);
  return from === null ? question.sentence : `${from} ${question.sentence}`;
}

export type More =
  | { code: string }
  | { plan: string }
  | { questions: string[] }
  | { message: string };
type Decided = { words: Words; more: More | null };

// What the user did not let the Bot do, or did with its plan. None for anything else.
export function decided(what: What): Decided | null {
  if (what.type === "plan" && what.reply !== null && what.reply !== "failed") {
    const did = { approved: "承認しました", replied: "返信しました", stopped: "中止しました" };
    const text = `計画${what.reply === "replied" ? "に" : "を"}${did[what.reply]}`;
    return { words: [{ text }], more: { plan: what.text } };
  }
  if (what.type === "asked" && what.reply?.type === "skipped") {
    const { questions } = what;
    const text = `${questions.length > 1 ? `${questions.length}件の` : ""}質問をスキップしました`;
    return { words: [{ text }], more: { questions } };
  }
  if (what.type === "server" && what.became.type !== "answered") {
    return { words: [{ text: ofServer(what, what.became) }], more: { message: what.message } };
  }
  if (what.type !== "step" || what.end?.outcome !== "refused") return null;
  const { tool } = what;
  switch (tool.type) {
    case "run": {
      const command = tool.command.trim();
      const words = [firstLine(command), { text: "を拒否しました" }];
      return { words, more: { code: command } };
    }
    case "edit":
    case "write":
    case "note":
    case "memory": {
      const words = [{ code: fileName(tool.path) }, { text: "の編集を拒否しました" }];
      return { words, more: null };
    }
    default:
      return { words: [{ code: nameOf(tool) }, { text: "の使用を拒否しました" }], more: null };
  }
}

type Undone = Exclude<Became, { type: "answered" }>;

function ofServer({ server, wanted }: OfServer, became: Undone): string {
  const from = fromServer(server, wanted);
  switch (became.type) {
    case "opened":
      return `${became.value} をブラウザで開きました`;
    case "accepted":
      return `${from}を承認しました`;
    case "declined":
      return `${from}${wanted === "answer" ? "に回答しませんでした" : "を拒否しました"}`;
    case "skipped":
      return `${from}をスキップしました`;
    case "takenBack":
      return `${from}が取り消されました`;
    case "unknown":
      return `${from}は Hako が対応していない形式です`;
  }
}

type Other = Exclude<Tool, { type: "run" | "edit" | "write" | "note" | "memory" }>;

// As the question named it.
function nameOf(tool: Other): string {
  if (tool.type === "other") return tool.name;
  return { read: "Read", search: "Grep", searchWeb: "WebSearch", fetch: "WebFetch" }[tool.type];
}
