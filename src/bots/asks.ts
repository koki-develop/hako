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
    case "ask":
      return about.value;
  }
}

// What a worker wants, after its name.
export function wish(about: About): string {
  const what = {
    run: "コマンドの実行の許可",
    edit: "ファイルの書き換えの許可",
    plan: "計画の確認",
  };
  const of = "value" in about ? `${named(about.value)}の使用の許可` : what[about.type];
  return `のワーカーが${of}を求めています`;
}

// A space goes only between Japanese and what is not.
export function named(name: string): string {
  return /[!-~]$/.test(name) ? `${name} ` : name;
}

type More = { code: string } | { plan: string } | { questions: string[] };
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
