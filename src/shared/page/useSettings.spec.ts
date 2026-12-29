import { mockIPC } from "@tauri-apps/api/mocks";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";

import { firstHotkeys } from "./testing";
import { useSettings } from "./useSettings";

test("the hotkeys show as they are once one was chosen, also the one it was taken from", async () => {
  mockIPC(() => ({
    hotkeys: firstHotkeys,
    launchAtLogin: true,
    aiFeatures: false,
  }));
  const { result } = renderHook(useSettings);
  await waitFor(() => expect(result.current.read).toBe(true));

  const taken = { ...firstHotkeys, launcher: "⇧ ⌘ V", clipboardHistory: null };
  act(() => result.current.hotkeysChosen(taken));
  expect(result.current.values).toEqual({
    hotkeys: { ...firstHotkeys, launcher: "⇧ ⌘ V", clipboardHistory: null },
    launchAtLogin: true,
    aiFeatures: false,
  });
});
