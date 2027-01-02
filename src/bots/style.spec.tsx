import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";

import { BotMark } from "../shared/ui/BotMark";
import { Menu } from "../shared/ui/Menu";
import { Choices } from "./asking/Choices";
import { begin } from "./asking/choosing";
import { Form } from "./asking/Form";
import { Wants } from "./composer/Composer";
import { Offers } from "./composer/Offers";
import { Queue } from "./composer/Queue";
import { Line } from "./conversation/Line";
import { Markdown } from "./conversation/Markdown";
import { ToldLine } from "./conversation/MessageLine";
import { Bubble, Chip } from "./conversation/Said";
import { ToEnd } from "./conversation/ToEnd";
import { Working } from "./conversation/Working";
import { Make } from "./making/Make";
import { MarkPicker } from "./making/MarkPicker";
import { Schedules } from "./making/Schedules";
import type { Lively } from "./marks/lively";
import { Sidebar } from "./sidebar/Sidebar";

import "../shared/style/values.css";
import "../shared/style/pointer.css";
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

test("the pointer stays an arrow over the rows of a menu, and is a hand over what opens it", () => {
  render(<MarkPicker mark={0} onMark={() => {}} onLeave={() => {}} />);
  const opens = screen.getByRole("button");
  expect(cursorOf(opens)).toBe("pointer");
  fireEvent.click(opens);
  const rows = screen.getAllByRole("menuitemradio");
  expect(new Set(rows.map(cursorOf))).toEqual(new Set(["default"]));
});

// The menu draws its own check mark with a line, which these have none of.
test("the marks to choose from have no line around them", () => {
  render(<MarkPicker mark={0} onMark={() => {}} onLeave={() => {}} />);
  fireEvent.click(screen.getByRole("button"));
  const marks = [...document.querySelectorAll('[role="menuitemradio"] .bot-mark')];
  const strokes = marks.map((mark) => getComputedStyle(mark).getPropertyValue("stroke"));
  expect(new Set(strokes)).toEqual(new Set(["none"]));
});

test("the pointer stays an arrow over a row of a menu that deletes", () => {
  const nothing = () => {};
  render(
    <Menu
      label="Bot"
      rows={[{ name: "削除…", danger: true }]}
      byKey={false}
      onClose={nothing}
      onChoose={nothing}
    />,
  );
  expect(cursorOf(screen.getByRole("menuitem"))).toBe("default");
});

test("the pointer turns into a hand over a field that opens a menu", () => {
  const options = ["a", "b", "c", "d", "e", "f", "g"].map((value) => ({ value, label: value }));
  const field = { description: null, required: true, type: "one", options, value: null } as const;
  const fields = ["国", "言語"].map((key) => ({ ...field, key, label: key }));
  render(<Form asks="" fields={fields} filled={{ 国: [], 言語: [] }} onFill={() => {}} />);
  expect(screen.getAllByRole("combobox").map(cursorOf)).toEqual(["pointer", "pointer"]);
});

test("the pointer stays an arrow over the commands above the box to write in", () => {
  render(
    <div>
      <Offers
        id="offers"
        commands={[{ name: "clear", description: "会話を消す", hint: null }]}
        selected={0}
        isNew
        onSelect={() => {}}
        onPick={() => {}}
      />
    </div>,
  );
  expect(cursorOf(screen.getByRole("option"))).toBe("default");
});

test("in the list of the Bots the pointer stays an arrow over all of a row", () => {
  const worker = { id: "a/1", title: "README を更新", runs: false, atWork: false, asks: false };
  const bot = { id: "a", name: "Hako", mark: 0, says: "", unread: false, asks: false };
  render(
    <Sidebar
      rows={[{ ...bot, atWork: false, expanded: true, workers: [worker] }]}
      lively={{ draws: () => () => {} } as unknown as Lively}
      open="a"
      onOpen={() => {}}
      onExpand={() => {}}
      onMake={() => {}}
      onRename={() => {}}
      onSetup={() => {}}
      onDelete={() => {}}
      onLeave={() => {}}
    />,
  );
  const [make, ...row] = screen.getAllByRole("button");
  expect(cursorOf(make)).toBe("pointer");
  // The Bot, the sign that shows its workers, and the worker.
  expect(row.map(cursorOf)).toEqual(["default", "default", "default"]);
});

test("the pointer stays an arrow over a schedule, and is a hand over its switch", () => {
  const schedule = { id: "1", name: "朝の確認", when: "毎日 9:00", prompt: "", paused: false };
  render(
    <Schedules schedules={[schedule]} onPause={() => {}} onDelete={() => {}} onLeave={() => {}} />,
  );
  expect(cursorOf(screen.getByRole("button"))).toBe("default");
  expect(cursorOf(screen.getByRole("switch"))).toBe("pointer");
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

test("the pointer turns into a hand over an image, and not over it once it is large", () => {
  const image = { id: "1", path: null, width: 100, height: 50 };
  render(<Bubble parts={[{ type: "image", value: image }]} />);
  const small = screen.getByRole("button");
  expect(cursorOf(small)).toBe("pointer");
  fireEvent.click(small);
  expect(cursorOf(document.querySelector("dialog"))).toBe("default");
});

test("the pointer is a hand over a file that opens, and an arrow over the lines and what opens nothing", () => {
  render(
    <>
      <Line words={[{ text: "開く" }]} isOpen={false} onToggle={() => {}} />
      <Line words={[{ text: "開かない" }]} isOpen={false} />
      <Chip attached={{ type: "file", path: "/a.txt", name: "a.txt" }} onOpen={() => {}} />
      <Chip attached={{ type: "loading", isImage: false, name: "b.txt" }} onOpen={() => {}} />
    </>,
  );
  const [line, chip] = screen.getAllByRole("button");
  expect([line, chip].map(cursorOf)).toEqual(["default", "pointer"]);
  const still = document.querySelectorAll("div.line, span.chip");
  expect(still).toHaveLength(2);
  expect([...still].map(cursorOf)).toEqual(["default", "default"]);
});

test("who sent a message is upright and larger than the sign that the line opens", () => {
  render(<ToldLine picture={<BotMark mark={0} small />} name="Hako" text="" onOpened={() => {}} />);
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

test("the pointer stays an arrow over the options, and is a hand over the buttons below them", () => {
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
  expect(cursorOf(screen.getByRole("radio", { name: "A" }))).toBe("default");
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
