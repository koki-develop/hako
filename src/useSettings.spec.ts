import { mockIPC } from "@tauri-apps/api/mocks";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";

import { useSettings } from "./useSettings";

test("a hotkey that was chosen leaves the ones of the other actions as they are", async () => {
  mockIPC(() => ({ hotkeys: { launcher: "⌥ Space", other: "⇧ ⌘ V" }, launchAtLogin: true }));
  const { result } = renderHook(useSettings);
  await waitFor(() => expect(result.current.read).toBe(true));

  act(() => result.current.hotkeyChosen("launcher", "⌃ ⌥ K"));
  expect(result.current.values).toEqual({
    hotkeys: { launcher: "⌃ ⌥ K", other: "⇧ ⌘ V" },
    launchAtLogin: true,
  });
});
