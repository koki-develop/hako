import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import type { Change, Values } from "../shared/page/backend";
import { firstHotkeys } from "../shared/page/testing";
import Settings from "./Settings";

let kept: Values | null;
let fails: boolean;

beforeEach(() => {
  kept = {
    hotkeys: firstHotkeys,
    launchAtLogin: false,
    aiFeatures: false,
    keepClipsFor: "month",
    emojiTone: "none",
  };
  fails = false;
  mockIPC(
    (command, args) => {
      if (command === "read_settings") {
        if (!kept) throw new Error("no");
        return kept;
      }
      if (command === "change_settings") {
        if (fails) throw new Error("no");
        kept = { ...kept!, ...(args as { change: Change }).change };
        return kept;
      }
    },
    { shouldMockEvents: true },
  );
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Settings />);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "絵文字と記号" }));
}

const tone = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });
const chosen = () =>
  screen
    .getAllByRole<HTMLInputElement>("radio")
    .filter(({ checked }) => checked)
    .map((one) => one.getAttribute("aria-label"));

test("a color of the skin is chosen by an emoji that has it", async () => {
  await start();
  expect(screen.getByRole("radiogroup", { name: "肌の色" })).toBeTruthy();
  expect(chosen()).toEqual(["黄色"]);
  fireEvent.click(tone("中間の肌色"));
  expect(chosen()).toEqual(["中間の肌色"]);
  await settle();
  expect(kept!.emojiTone).toBe("medium");
});

test("it is what it was when it cannot be changed, and none can be chosen when it is not known", async () => {
  fails = true;
  await start();
  fireEvent.click(tone("濃い肌色"));
  await settle();
  expect(chosen()).toEqual(["黄色"]);

  kept = null;
  fireEvent.focus(window);
  await settle();
  expect(tone("黄色").disabled).toBe(true);
});

test("the emoji have a hotkey of their own", async () => {
  await start();
  const hotkey = screen.getByRole("button", { name: /^絵文字と記号を開く/ });
  expect(hotkey.textContent).toContain("Space");
});
