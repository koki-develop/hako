import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { PushButton } from "../ui/buttons";
import { start } from "./start";

test("shows the page, with what every page goes with", async () => {
  const recorded: string[] = [];
  mockIPC((command, args) => {
    if (command === "record_page_error") recorded.push((args as { message: string }).message);
  });
  document.body.innerHTML = '<div id="root"></div>';

  act(() => start(<PushButton>はじめる</PushButton>));

  expect(fireEvent.contextMenu(screen.getByText("はじめる"))).toBe(false);
  expect(getComputedStyle(screen.getByRole("button")).cursor).toBe("pointer");
  window.dispatchEvent(new ErrorEvent("error", { message: "Script error." }));
  await expect.poll(() => recorded).toEqual(["uncaught error: Script error."]);
});
