import { mockIPC } from "@tauri-apps/api/mocks";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";

import { useSettings } from "./useSettings";

test("the hotkeys that were chosen show, with nothing else changed", async () => {
  mockIPC(() => ({ hotkeys: { launcher: "⌥ Space" }, launchAtLogin: true }));
  const { result } = renderHook(useSettings);
  await waitFor(() => expect(result.current.read).toBe(true));

  act(() => result.current.hotkeysChosen({ launcher: "⌃ ⌥ K" }));
  expect(result.current.values).toEqual({
    hotkeys: { launcher: "⌃ ⌥ K" },
    launchAtLogin: true,
  });
});
