import { mockIPC } from "@tauri-apps/api/mocks";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";

import type { Hotkeys } from "./backend";
import { useSettings } from "./useSettings";

test("the hotkeys show as they are once one was chosen, also the one it was taken from", async () => {
  mockIPC(() => ({ hotkeys: { launcher: "⌥ Space", other: "⇧ ⌘ V" }, launchAtLogin: true }));
  const { result } = renderHook(useSettings);
  await waitFor(() => expect(result.current.read).toBe(true));

  // Hako has no other action yet.
  const taken = { launcher: "⇧ ⌘ V", other: null } as Hotkeys;
  act(() => result.current.hotkeysChosen(taken));
  expect(result.current.values).toEqual({
    hotkeys: { launcher: "⇧ ⌘ V", other: null },
    launchAtLogin: true,
  });
});
