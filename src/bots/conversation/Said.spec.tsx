import { mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Part } from "../backend";
import { Bubble, Said } from "./Said";

let shown: unknown[];
const stops = vi.fn();

const image = (id: string, width: number, height: number, path: string | null = null): Part => ({
  type: "image",
  value: { id, path, width, height },
});
const text = (value: string): Part => ({ type: "text", value });

beforeEach(() => {
  shown = [];
  mockIPC((command, args) => {
    if (command === "show_file") shown.push((args as { path: string }).path);
  });
  // jsdom has no dialogs.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  stops.mockClear();
  return cleanup;
});

const bubble = () => document.querySelector(".said");
const above = () =>
  [...document.querySelectorAll<HTMLImageElement>(".images img")].map(
    ({ src, width, height }) => `${src} ${width}x${height}`,
  );

test("has each thing where the user put it, and the images above it too", () => {
  render(
    <Bubble
      parts={[
        text("一覧、"),
        image("a", 1000, 500),
        text(" は下が切れてる。"),
        image("b", 100, 200, "/x/ui.png"),
        { type: "file", value: { path: "/x/hako.log" } },
      ]}
    />,
  );
  expect(bubble()?.textContent).toBe("一覧、画像1 は下が切れてる。ui.pnghako.log");
  expect(above()).toEqual(["picture://localhost/a 248x124", "picture://localhost/b 62x124"]);
  expect(screen.getAllByRole("button").map((button) => button.getAttribute("aria-label"))).toEqual([
    "画像1、画像",
    "ui.png、画像",
    "画像1、画像",
    "ui.png、画像",
    "hako.log、ファイル",
  ]);

  fireEvent.click(screen.getByRole("button", { name: "hako.log、ファイル" }));
  expect(shown).toEqual(["/x/hako.log"]);
});

test("an image alone has no text below it, and is as large as it is up to a limit", () => {
  const { rerender } = render(<Bubble parts={[image("a", 1000, 500)]} />);
  expect(bubble()).toBeNull();
  expect(above()).toEqual(["picture://localhost/a 280x140"]);
  rerender(<Bubble parts={[image("a", 30, 20)]} />);
  expect(above()).toEqual(["picture://localhost/a 30x20"]);
  rerender(<Bubble parts={[image("a", 3000, 4)]} />);
  expect(above()).toEqual(["picture://localhost/a 280x4"]);
  rerender(<Bubble parts={[image("a", 3000, 40), image("b", 100, 9000)]} />);
  expect(above()).toEqual(["picture://localhost/a 320x124", "picture://localhost/b 24x124"]);
  // With a file there is something to say of it.
  rerender(<Bubble parts={[image("a", 30, 20), { type: "file", value: { path: "/x/" } }]} />);
  expect(bubble()?.textContent).toBe("画像1x");
});

test("the place of an image that is gone stays empty", () => {
  render(<Bubble parts={[text("a"), image("a", 100, 50)]} />);
  for (const picture of document.querySelectorAll("img")) fireEvent.error(picture);
  expect(document.querySelector("img")).toBeNull();
  const left = document.querySelector<HTMLElement>(".images .picture")!;
  expect(left.style.cssText).toBe("width: 100px; height: 50px;");
  expect(bubble()?.textContent).toBe("a画像1");

  fireEvent.click(screen.getAllByRole("button")[0]);
  fireEvent.error(document.querySelector("dialog img")!);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("shows an image large until Escape or a click, which is for nothing else", () => {
  const listener = (event: KeyboardEvent) => event.defaultPrevented || stops();
  document.addEventListener("keydown", listener);
  render(<Bubble parts={[text("a"), image("a", 30, 20)]} />);
  for (const open of screen.getAllByRole("button")) {
    fireEvent.click(open);
    const large = screen.getByRole("dialog", { name: "画像1、画像" });
    fireEvent.keyDown(large, { key: "a" });
    expect(stops).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(large, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(stops).toHaveBeenCalledTimes(1);
    fireEvent.click(open);
    fireEvent.click(screen.getByRole("dialog"));
    expect(screen.queryByRole("dialog")).toBeNull();
    stops.mockClear();
  }
  document.removeEventListener("keydown", listener);
});

test("has nothing to press where it is on one line", () => {
  render(<Said parts={[text("a "), image("a", 30, 20), { type: "command", value: "/b" }]} />);
  expect(document.body.textContent).toBe("a 画像1/b");
  expect(screen.queryByRole("button")).toBeNull();
});
