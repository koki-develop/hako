import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import type { Values } from "../shared/page/backend";
import { firstHotkeys, seen } from "../shared/page/testing";
import Settings from "./Settings";

let kept: Values;
let asked: string[];

beforeEach(() => {
  asked = [];
  kept = {
    hotkeys: firstHotkeys,
    launchAtLogin: false,
    aiFeatures: true,
    keepClipsFor: "month",
    emojiTone: "none",
    translationModel: "sonnet",
  };
  mockIPC(
    (command, args) => {
      asked.push(command);
      if (command === "change_settings") {
        kept = { ...kept, ...(args as { change: Partial<Values> }).change };
      }
      if (command.endsWith("_settings")) return kept;
      return undefined;
    },
    { shouldMockEvents: true },
  );
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function show() {
  render(<Settings />);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "翻訳" }));
}

test("the model that translates is chosen there", async () => {
  await show();
  const model = screen.getByLabelText<HTMLSelectElement>("モデル");
  expect([...model.options].map(({ text }) => text)).toEqual(["Opus", "Sonnet", "Haiku"]);
  expect(model.value).toBe("sonnet");
  fireEvent.change(model, { target: { value: "opus" } });
  await settle();
  expect(kept.translationModel).toBe("opus");
  expect(model.value).toBe("opus");
});

test("the hotkey that translates a selection is there", async () => {
  await show();
  const hotkeys = screen.getByRole("group", { name: "ホットキー" });
  expect(within(hotkeys).getByText("選択した文を翻訳")).toBeDefined();
  expect(seen(hotkeys)).toContain("⌘ J");
});

test("while the AI features are off, a press leads to where they are turned on", async () => {
  kept.aiFeatures = false;
  await show();
  expect(screen.getByText("モデル").closest("[inert]")).not.toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "AI 機能を有効化" }));
  expect(asked).toContain("ask_for_ai");
});

test("a Hako without AI features has no page for it", async () => {
  kept.aiFeatures = null;
  delete kept.translationModel;
  render(<Settings />);
  await settle();
  expect(screen.queryByRole("button", { name: "翻訳" })).toBeNull();
});
