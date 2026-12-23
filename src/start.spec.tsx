import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { start } from "./start";

test("shows the page, with what every page goes with", async () => {
  const recorded: string[] = [];
  mockIPC((command, args) => {
    if (command === "record_page_error") recorded.push((args as { message: string }).message);
  });
  document.body.innerHTML = '<div id="root"></div>';

  act(() => start(<p>はじめる</p>));

  expect(fireEvent.contextMenu(screen.getByText("はじめる"))).toBe(false);
  window.dispatchEvent(new ErrorEvent("error", { message: "Script error." }));
  await expect.poll(() => recorded).toEqual(["uncaught error: Script error."]);
});
