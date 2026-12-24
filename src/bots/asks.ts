// What a Bot asks before it goes on, in words. Nothing here draws or asks anything.

import type { About, Tool, What } from "./backend";
import type { Words } from "./past";
import { fileName } from "./work";

// How long nothing answers a question after it came, in milliseconds: the user can have
// meant what was there before it.
export const NEW = 500;

export function sentence(about: About): string {
  switch (about.type) {
    case "run":
      return "このコマンドの実行を許可しますか？";
    case "edit":
      return "このファイルの書き換えを許可しますか？";
    case "plan":
      return "この計画で進めますか？";
    case "use":
      return `${named(about.value)}の使用を許可しますか？`;
  }
}

// A space goes only between Japanese and what is not.
export function named(name: string): string {
  return /[!-~]$/.test(name) ? `${name} ` : name;
}

type Decided = { words: Words; more: { code: string } | { plan: string } | null };

// What the user did not let the Bot do, or did with its plan. None for anything else.
export function decided(what: What): Decided | null {
  if (what.type === "plan" && what.reply !== null && what.reply !== "failed") {
    const did = { approved: "承認しました", replied: "返信しました", stopped: "中止しました" };
    const text = `計画${what.reply === "replied" ? "に" : "を"}${did[what.reply]}`;
    return { words: [{ text }], more: { plan: what.text } };
  }
  if (what.type !== "step" || what.end?.outcome !== "refused") return null;
  const { tool } = what;
  switch (tool.type) {
    case "run": {
      const command = tool.command.trim();
      const words = [{ code: command.split("\n")[0] }, { text: "を拒否しました" }];
      return { words, more: { code: command } };
    }
    case "edit":
    case "write": {
      const words = [{ code: fileName(tool.path) }, { text: "の書き換えを拒否しました" }];
      return { words, more: null };
    }
    default:
      return { words: [{ code: nameOf(tool) }, { text: "の使用を拒否しました" }], more: null };
  }
}

type Other = Exclude<Tool, { type: "run" | "edit" | "write" }>;

// As the question named it.
function nameOf(tool: Other): string {
  if (tool.type === "other") return tool.name;
  return { read: "Read", search: "Grep", searchWeb: "WebSearch", fetch: "WebFetch" }[tool.type];
}
