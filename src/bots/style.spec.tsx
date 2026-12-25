import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { Choices } from "./Choices";
import { begin } from "./choosing";
import { Line } from "./Line";
import { Make } from "./Make";
import { Markdown } from "./Markdown";
import { Menu } from "./Menu";
import { Offers } from "./Offers";
import { Bubble, Chip } from "./Said";

import "./style.css";

beforeEach(() => {
  // jsdom lays nothing out.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  Element.prototype.scrollIntoView = () => {};
  // jsdom has no dialogs.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
  return cleanup;
});

const cursorOf = (element: Element | null) => getComputedStyle(element!).cursor;

test("the pointer turns into a hand over a button, and not over one that cannot be pressed", () => {
  render(<Make ref={null} mark={0} onMake={() => {}} />);
  // It makes the Bot, once the Bot has a name.
  const make = document.querySelector('button[type="submit"]');
  // A press goes to what is around it, as the page would hear of none on it.
  expect(getComputedStyle(make!).pointerEvents).toBe("none");
  expect(cursorOf(make)).toBe("default");
  fireEvent.change(document.querySelector("input")!, { target: { value: "調べもの" } });
  expect(cursorOf(make)).toBe("pointer");
});

test("the pointer turns into a hand over the rows of a menu", () => {
  render(
    <Menu
      label="モデル"
      rows={[{ name: "Opus", chosen: true }, { name: "Sonnet", chosen: false }, { name: "削除…" }]}
      byKey={false}
      onClose={() => {}}
      onChoose={() => {}}
    />,
  );
  const rows = [...screen.getAllByRole("menuitemradio"), screen.getByRole("menuitem")];
  expect(rows.map(cursorOf)).toEqual(["pointer", "pointer", "pointer"]);
});

test("the pointer turns into a hand over the commands above the box to write in", () => {
  render(
    <div>
      <Offers
        id="offers"
        commands={[{ name: "clear", description: "会話を消す", hint: null }]}
        selected={0}
        onSelect={() => {}}
        onPick={() => {}}
      />
    </div>,
  );
  expect(cursorOf(screen.getByRole("option"))).toBe("pointer");
});

test("the pointer turns into a hand over a link in an answer", () => {
  render(<Markdown text="[ここ](https://a.example/b)" />);
  expect(cursorOf(screen.getByRole("link"))).toBe("pointer");
});

test("the pointer turns into a hand over an image, small and large", () => {
  const image = { id: "1", path: null, width: 100, height: 50 };
  render(<Bubble parts={[{ type: "image", value: image }]} />);
  const small = screen.getByRole("button");
  expect(cursorOf(small)).toBe("pointer");
  fireEvent.click(small);
  expect(cursorOf(document.querySelector("dialog"))).toBe("pointer");
});

test("the pointer stays an arrow over what looks the same and opens nothing", () => {
  render(
    <>
      <Line words={[{ text: "開く" }]} isOpen={false} onToggle={() => {}} />
      <Line words={[{ text: "開かない" }]} isOpen={false} />
      <Chip attached={{ type: "file", path: "/a.txt", name: "a.txt" }} onOpen={() => {}} />
      <Chip attached={{ type: "loading", isImage: false, name: "b.txt" }} onOpen={() => {}} />
    </>,
  );
  const [line, chip] = screen.getAllByRole("button");
  expect([line, chip].map(cursorOf)).toEqual(["pointer", "pointer"]);
  const still = document.querySelectorAll("div.line, span.chip");
  expect(still).toHaveLength(2);
  expect([...still].map(cursorOf)).toEqual(["default", "default"]);
});

test("among the options the hand is over what can be chosen or pressed now, and over nothing else", () => {
  const questions = [
    { question: "どれにしますか？", several: false, options: [{ label: "A", description: null }] },
    { question: "ほかには？", several: true, options: [{ label: "B", description: null }] },
  ];
  render(
    <Choices
      questions={questions}
      choosing={begin(questions)}
      onChoosing={() => {}}
      isMeant={() => true}
      onSend={() => {}}
    />,
  );
  expect(cursorOf(screen.getByRole("radio", { name: "A" }))).toBe("pointer");
  expect(cursorOf(document.querySelector("label.option"))).toBe("text");
  // The first question has none before it, and nothing is chosen yet.
  expect(cursorOf(screen.getByRole("button", { name: "前の質問" }))).toBe("default");
  expect(cursorOf(screen.getByRole("button", { name: "次の質問" }))).toBe("pointer");
  expect(cursorOf(screen.getByRole("button", { name: "送信" }))).toBe("default");
});
