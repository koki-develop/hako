import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { trimCaret } from "./caret";
import { FieldCopy } from "./FieldCopy";

// Ten letters go in a line, each 10 wide and 18 tall, in lines of 27. jsdom lays nothing out.
const ACROSS = 10;
let stops: (() => void)[] = [];

function rect(line: number, column: number, width = 10) {
  return new DOMRect(100 + column * 10, 200 + line * 27 + 4.5, width, 18);
}

// How many lines are above the block that a text is in.
function above(node: Node): number {
  const block = node.parentElement!;
  const before = Array.from(block.parentElement!.children).slice(
    0,
    Array.from(block.parentElement!.children).indexOf(block),
  );
  return before.reduce((all, { textContent }) => all + Math.ceil(textContent.length / ACROSS), 0);
}

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  Range.prototype.getClientRects = function () {
    const at = this.startOffset;
    const line = above(this.startContainer) + Math.floor(at / ACROSS);
    const all = [rect(line, at % ACROSS)];
    // As WebKit has it for the first letter of a folded line.
    if (at > 0 && at % ACROSS === 0) all.unshift(rect(line - 1, ACROSS, 0));
    return all as unknown as DOMRectList;
  };
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
    new DOMRect(100, 200, 100, 270),
  );
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(100);
});

afterEach(() => {
  for (const stop of stops) stop();
  stops = [];
  cleanup();
});

/** Where it is covered: at the end of a line, and at the start of one. */
function covers(box: HTMLElement) {
  if (!box.hasAttribute("data-caret")) return null;
  const at = (name: string) =>
    ["x", "y"].map((to) => parseFloat(box.style.getPropertyValue(`--caret-${name}-${to}`)));
  return { end: at("end"), start: at("start") };
}

function trimmed(html: string, find: (box: HTMLElement) => [Node, number] | null) {
  const box = document.createElement("div");
  box.innerHTML = html;
  document.body.append(box);
  const { look, stop } = trimCaret(box, () => find(box));
  stops.push(stop, () => box.remove());
  look();
  return box;
}

test("covers the caret between two letters, over the text", () => {
  const box = trimmed("<p>abcdefghijklmno</p>", (box) => [box.querySelector("p")!.firstChild!, 13]);
  // One pixel is on each side of its place.
  expect(covers(box)).toEqual({ end: [29, 31], start: [29, 31] });
  expect(box.style.getPropertyValue("--caret-text")).toBe("18px");
});

test("covers both ends where a line is folded, and stays in the box", () => {
  const box = trimmed("<p>abcdefghijklmno</p>", (box) => [box.querySelector("p")!.firstChild!, 10]);
  expect(covers(box)).toEqual({ end: [98, 4], start: [0, 31] });
});

test("covers no more than there is of the text, which would scroll otherwise", () => {
  const box = trimmed("<p>abcdefghijklmno</p>", (box) => [box.querySelector("p")!.firstChild!, 13]);
  const room = () => box.style.getPropertyValue("--caret-end-room");
  expect(room()).toBe(`${270 - 31 - 18}px`);
  vi.spyOn(box.querySelector("p")!, "getBoundingClientRect").mockReturnValue(
    new DOMRect(100, 200, 100, 54),
  );
  document.dispatchEvent(new Event("selectionchange"));
  expect(room()).toBe("5px");
});

test("covers the caret beside what is attached", () => {
  const spans = [rect(1, 3, 20)] as unknown as DOMRectList;
  vi.spyOn(HTMLSpanElement.prototype, "getClientRects").mockReturnValue(spans);
  const beside = (at: number) =>
    covers(trimmed("<p><span></span><img></p>", (box) => [box.querySelector("p")!, at]));
  // All of it is after its place there.
  expect(beside(0)).toEqual({ end: [30, 31], start: [30, 31] });
  expect(beside(1)).toEqual({ end: [50, 31], start: [50, 31] });
});

test("goes along with what is scrolled", () => {
  const find = (box: HTMLElement): [Node, number] => [box.querySelector("p")!.firstChild!, 13];
  const box = trimmed("<p>abcdefghijklmno</p>", find);
  vi.spyOn(box, "scrollTop", "get").mockReturnValue(50);
  document.dispatchEvent(new Event("selectionchange"));
  expect(covers(box)!.end).toEqual([29, 81]);
});

test("covers nothing in an empty line or without a caret", () => {
  let place: [Node, number] | null = null;
  const box = trimmed("<p><br></p><p>abc</p>", () => place);
  expect(covers(box)).toBeNull();
  place = [box.querySelector("p")!, 0];
  document.dispatchEvent(new Event("selectionchange"));
  expect(covers(box)).toBeNull();
  place = [box.querySelectorAll("p")[1].firstChild!, 1];
  document.dispatchEvent(new Event("selectionchange"));
  expect(covers(box)).not.toBeNull();
  place = null;
  document.dispatchEvent(new Event("selectionchange"));
  expect(covers(box)).toBeNull();
});

function Field() {
  const [value, setValue] = useState("");
  return (
    <label>
      <textarea value={value} onChange={({ target }) => setValue(target.value)} />
      <FieldCopy text={value} />
    </label>
  );
}

test("covers the caret of a field in the line it is in, also an empty one", () => {
  render(<Field />);
  const field = screen.getByRole<HTMLTextAreaElement>("textbox");
  const box = field.parentElement!;
  const put = (from: number, to = from) => {
    field.setSelectionRange(from, to);
    document.dispatchEvent(new Event("selectionchange"));
    return covers(box)?.start ?? null;
  };
  field.focus();
  fireEvent.change(field, { target: { value: "abc\n\nde" } });
  expect(put(2)).toEqual([19, 4]);
  expect(put(4)).toEqual([0, 31]);
  expect(put(7)).toEqual([19, 58]);
  expect(put(0, 7)).toBeNull();
  // What is typed moves it with no word of the selection.
  fireEvent.change(field, { target: { value: "abc\n\ndef" } });
  field.setSelectionRange(8, 8);
  fireEvent.change(field, { target: { value: "abc\n\ndefg" } });
  expect(covers(box)?.start).toEqual([39, 58]);
  field.blur();
  expect(put(2)).toBeNull();
});
