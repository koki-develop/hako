import { expect, test } from "vitest";

import type { Runs } from "../backend";
import { choicesOf } from "./runs";

const EFFORTS = ["low", "medium", "high", "xhigh", "max"];

const models: Runs["models"] = [
  { value: "default", id: "sonnet-5", name: "Default (recommended)", efforts: EFFORTS },
  { value: "sonnet", id: "sonnet-5", name: "Sonnet", efforts: EFFORTS },
  { value: "opus", id: "opus-5", name: "Opus", efforts: ["low", "max"] },
  { value: "haiku", id: "haiku-5", name: "Haiku", efforts: [] },
];

function runs(chosen: Partial<Runs["chosen"]>, model = "opus-5", effort: string | null = "max") {
  return { chosen: { model: null, effort: null, ...chosen }, now: { model, effort }, models };
}

function names({ rows }: { rows: { name: string; chosen: boolean }[] }): string[] {
  return rows.map(({ name, chosen }) => (chosen ? `[${name}]` : name));
}

test("says what the default is, and has it chosen", () => {
  const { model, effort } = choicesOf(runs({}, "sonnet-5", "xhigh"));
  expect(model?.now).toBe("Sonnet");
  expect(names(model!)).toEqual(["[デフォルト]", "Sonnet", "Opus", "Haiku"]);
  expect(effort?.now).toBe("XHigh");
  expect(names(effort!)).toEqual(["[デフォルト]", "Low", "Medium", "High", "XHigh", "Max"]);
});

test("changes one and keeps the other", () => {
  const { model, effort } = choicesOf(runs({ model: "opus", effort: "max" }));
  expect(names(model!)).toEqual(["デフォルト", "Sonnet", "[Opus]", "Haiku"]);
  expect(model?.rows.map(({ choice }) => choice)).toEqual([
    { model: null, effort: "max" },
    { model: "sonnet", effort: "max" },
    { model: "opus", effort: "max" },
    { model: "haiku", effort: "max" },
  ]);
  expect(names(effort!)).toEqual(["デフォルト", "Low", "[Max]"]);
  expect(effort?.rows[0].choice).toEqual({ model: "opus", effort: null });
});

test("has a model that is only in the settings of the user", () => {
  const { model, effort } = choicesOf(runs({}, "claude-opus-4-1", null));
  expect(model?.now).toBe("claude-opus-4-1");
  expect(names(model!)[0]).toBe("[デフォルト]");
  expect(effort).toBeNull();
});

test("says what it runs with also when the user changed that in the conversation", () => {
  const { model, effort } = choicesOf(runs({ model: "opus", effort: "max" }, "sonnet-5", "high"));
  expect(model?.now).toBe("Sonnet");
  expect(names(model!)).toEqual(["デフォルト", "Sonnet", "[Opus]", "Haiku"]);
  expect(effort?.now).toBe("High");
  expect(names(effort!)).toHaveLength(6);

  const same = { value: "opus[1m]", id: "opus-5", name: "Opus (1M context)", efforts: EFFORTS };
  const more = { ...runs({ model: "opus[1m]" }), models: [...models, same] };
  expect(choicesOf(more).model?.now).toBe("Opus (1M context)");
});

test("has nothing that is not known, and no effort for a model that makes none", () => {
  const none = { model: null, effort: null };
  expect(choicesOf({ ...runs({}), now: null })).toEqual(none);
  expect(choicesOf({ ...runs({}), models: [] })).toEqual(none);
  expect(choicesOf(runs({ model: "haiku" }, "haiku-5", null)).effort).toBeNull();
  expect(choicesOf(runs({ model: "haiku" }, "haiku-5", null)).model?.now).toBe("Haiku");
});
