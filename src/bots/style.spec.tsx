import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";

import { BotMark } from "../shared/ui/BotMark";
import { Choices } from "./asking/Choices";
import { begin } from "./asking/choosing";
import { Wants } from "./composer/Composer";
import { Offers } from "./composer/Offers";
import { Queue } from "./composer/Queue";
import { Line } from "./conversation/Line";
import { Markdown } from "./conversation/Markdown";
import { MessageLine } from "./conversation/MessageLine";
import { Bubble, Chip } from "./conversation/Said";
import { ToEnd } from "./conversation/ToEnd";
import { Working } from "./conversation/Working";
import { Make } from "./making/Make";
import { Menu } from "./Menu";

import "../shared/style/values.css";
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

/** Has the page be as macOS has it with this on, which jsdom cannot be told. */
function turnOn(query: string) {
  const rules = [...document.styleSheets]
    .flatMap((sheet) => [...sheet.cssRules])
    .filter((rule) => rule instanceof CSSMediaRule && rule.conditionText === query);
  expect(rules).not.toHaveLength(0);
  for (const rule of rules as CSSMediaRule[]) {
    rule.media.mediaText = "all";
    onTestFinished(() => {
      rule.media.mediaText = query;
    });
  }
}

function turnDark() {
  document.documentElement.style.colorScheme = "dark";
  onTestFinished(() => document.documentElement.removeAttribute("style"));
}

type Colour = [red: number, green: number, blue: number, alpha: number];

/** The first colour in the value of a property, each part of it from 0 to 1. */
function colourIn(value: string): Colour {
  const [, name, inside] = /(rgba?|color)\(([^)]+)\)/.exec(value)!;
  const parts = inside.match(/[\d.]+/g)!.map(Number);
  const [red, green, blue] = parts.map((part) => (name === "color" ? part : part / 255));
  return [red, green, blue, parts[3] ?? 1];
}

/** How far a colour stands out from what is next to it, by WCAG, on the surface it is on. */
function contrast(colour: Colour, on: Colour, nextTo = on) {
  const seen = on.map((part, at) => colour[at] * colour[3] + part * (1 - colour[3])) as Colour;
  const [dark, light] = [luminance(seen), luminance(nextTo)].sort((a, b) => a - b);
  return (light + 0.05) / (dark + 0.05);
}

function luminance([red, green, blue]: Colour) {
  const [r, g, b] = [red, green, blue].map((part) =>
    part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4,
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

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

test("the button to the end is out of the way of the commands, which are in its place", () => {
  const drawn = (offers: boolean) => (
    <div className="composer">
      <ToEnd ref={null} below="new" onPress={() => {}} onScroll={() => {}} />
      {offers && <ul className="offers" />}
    </div>
  );
  const { rerender } = render(drawn(false));
  const isSeen = () => getComputedStyle(document.querySelector(".to-end")!).visibility;
  expect(isSeen()).toBe("visible");
  rerender(drawn(true));
  expect(isSeen()).toBe("hidden");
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

test("who sent a message is upright and larger than the sign that the line opens", () => {
  render(
    <MessageLine
      picture={<BotMark mark={0} small />}
      words={[{ text: "Hako" }]}
      text=""
      onOpened={() => {}}
    />,
  );
  const [sign, picture] = [...screen.getByRole("button").querySelectorAll<SVGElement>("svg")]
    .filter((svg) => svg.matches(".mark > *, .bot-mark"))
    .map((svg) => getComputedStyle(svg));
  expect([sign.width, sign.transform]).toEqual(["12px", "rotate(-90deg)"]);
  expect(picture.width).toBe("20px");
  expect(picture.transform).not.toContain("rotate");
});

test("a command with more lines has one sign of it, which is no part of the command", () => {
  const tool = { type: "run", command: "ls -a\npwd" } as const;
  render(
    <>
      <Line words={[{ code: "ls -a", goesOn: true }]} isOpen={false} />
      <Working work={{ id: "1", since: null, tool, asked: true }} />
      <Line words={[{ code: "ls -a" }]} isOpen={false} />
    </>,
  );
  const [said, doing, whole] = screen.getAllByText("ls -a");
  // Where the line is cut, the sign is cut away with it.
  for (const line of [said, doing]) {
    const { overflow, textOverflow, whiteSpace } = getComputedStyle(line);
    expect([overflow, textOverflow]).toEqual(["hidden", "ellipsis"]);
    expect(whiteSpace).toMatch(/^(pre|nowrap)$/);
  }
  const rules = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules]);
  const signs = rules.filter(
    (rule) => rule instanceof CSSStyleRule && rule.style.content.includes("…"),
  ) as CSSStyleRule[];
  expect(signs).toHaveLength(1);
  const marked = signs[0].selectorText.replace("::after", "");
  expect([said, doing, whole].map((line) => line.matches(marked))).toEqual([true, true, false]);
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

const looks = [
  ["light", () => {}],
  ["dark", turnDark],
] as const;

test.each(looks)("what to write after a command reads, %s", (_, turn) => {
  turn();
  const command = { name: "compact", description: "会話を圧縮", hint: "[何を残すか]" };
  render(
    <div className="box">
      <Wants picked={command} written={[{ type: "text", value: "/compact " }]} />
    </div>,
  );
  const words = getComputedStyle(document.querySelector(".wants")!);
  const box = getComputedStyle(document.querySelector(".box")!);
  expect(contrast(colourIn(words.color), colourIn(box.backgroundColor))).toBeGreaterThanOrEqual(
    4.5,
  );
});

test.each(looks)("with more contrast, a line parts the queue from the box, %s", (_, turn) => {
  turn();
  turnOn("(prefers-contrast: more)");
  render(
    <main>
      <div className="composer">
        <Queue
          queue={[{ id: "1", parts: [{ type: "text", value: "README も直して" }] }]}
          selected={null}
          onSelect={() => {}}
          onLeave={() => {}}
          onNow={() => {}}
          onBack={() => {}}
          onDrop={() => {}}
        />
        <div className="box" />
      </div>
    </main>,
  );
  const paper = colourIn(getComputedStyle(document.querySelector("main")!).backgroundColor);
  const under = getComputedStyle(document.querySelector(".composer")!, "::after");
  const queue = colourIn(under.backgroundColor);
  const over = getComputedStyle(document.querySelector(".box")!);
  const box = colourIn(over.backgroundColor);
  // Each line is drawn around its own surface, and so on what that one lies on.
  const ratios = [
    contrast(colourIn(over.boxShadow), queue),
    contrast(colourIn(over.boxShadow), queue, box),
    contrast(colourIn(under.boxShadow), paper),
    contrast(colourIn(under.boxShadow), paper, queue),
  ];
  expect(Math.min(...ratios)).toBeGreaterThanOrEqual(3);
});
