import { invoke } from "@tauri-apps/api/core";
import { render } from "@testing-library/react";
import { expect, it, vi } from "vitest";

import { Toast } from "./Toast";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => {}) }));

it("says that something was copied, and nothing else", () => {
  const { container } = render(<Toast />);

  expect(container.textContent).toBe("コピーしました");
  // The check mark says no more than the words.
  expect(container.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
});

it("tells Rust that it is there to be shown", () => {
  render(<Toast />);

  expect(invoke).toHaveBeenCalledExactlyOnceWith("toast_ready");
});
