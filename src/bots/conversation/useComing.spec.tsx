import { act, render } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Item } from "../backend";
import { Markdown } from "./Markdown";
import type { Talk } from "./talk";
import { useComing } from "./useComing";

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance", "Date"],
  });
  setStill(false);
  // Each letter is 10 points wide, and all are in one line.
  const rect = (left: number, right: number) => [
    { left, right, width: right - left, top: 0, bottom: 20 },
  ];
  Range.prototype.getClientRects = function () {
    return rect(10 * this.startOffset, 10 * this.endOffset) as never;
  };
  Element.prototype.getClientRects = function () {
    return rect(0, 10 * this.textContent!.length) as never;
  };
  // jsdom keeps no mask.
  const { setProperty, removeProperty } = CSSStyleDeclaration.prototype;
  vi.spyOn(CSSStyleDeclaration.prototype, "setProperty").mockImplementation(function (
    this: CSSStyleDeclaration,
    name,
    value,
  ) {
    if (name === "mask-image") masks.set(this, value!);
    else setProperty.call(this, name, value);
  });
  vi.spyOn(CSSStyleDeclaration.prototype, "removeProperty").mockImplementation(function (
    this: CSSStyleDeclaration,
    name,
  ) {
    masks.delete(this);
    return removeProperty.call(this, name);
  });
  return () => vi.useRealTimers();
});

const masks = new WeakMap<CSSStyleDeclaration, string>();
const maskOf = ({ style }: HTMLElement) => masks.get(style) ?? "";

let onStill = () => {};
function setStill(matches: boolean) {
  vi.stubGlobal("matchMedia", () => ({
    matches,
    addEventListener: (_: string, listener: () => void) => (onStill = listener),
    removeEventListener: () => {},
  }));
}

const answer = (id: string, text: string): Item => ({
  id,
  at: null,
  what: { type: "answer", text, cut: false },
});
const NONE = { items: [], writing: "", answers: 0, arrived: null } as Partial<Talk>;

function Shown({ talk }: { talk: Talk }) {
  const coming = useComing(talk);
  if (coming === null) return <p>nothing</p>;
  if (coming.text.trim() === "") return null;
  return (
    <div key={coming.answer} data-item={coming.item} ref={coming.ref}>
      <Markdown text={coming.text} unfinished runs />
    </div>
  );
}

function show(talk: Partial<Talk>) {
  const { container, rerender } = render(<Shown talk={talk as Talk} />);
  return {
    container,
    now: (talk: Partial<Talk>) => rerender(<Shown talk={talk as Talk} />),
    isOver: () => container.textContent === "nothing",
  };
}

function pass(time: number) {
  // Each picture draws what the one before it led to.
  for (let to = 0; to < time; to += 16) act(() => vi.advanceTimersByTime(16));
}

// How much of each letter that is not there yet shows, from 0 to 100.
function inks(container: HTMLElement): number[] {
  const runs = [...container.querySelectorAll<HTMLElement>("[data-run]")];
  return runs.flatMap((run) =>
    [...maskOf(run).matchAll(/\/ ([\d.]+)%/g)].map(([, ink]) => Number(ink)),
  );
}

const TEXT = "これは**太字**と `code` のある、少し長めの日本語の返答です。";
const PLAIN = "これは太字と code のある、少し長めの日本語の返答です。";

test("comes letter by letter, and is over 0.8 seconds after all has arrived", () => {
  const { container, now, isOver } = show(NONE);
  expect(isOver()).toBe(true);
  now({ ...NONE, writing: TEXT, answers: 1 });
  pass(200);
  const first = container.textContent;
  expect(first.length).toBeGreaterThan(0);
  expect(PLAIN.startsWith(first)).toBe(true);
  const faint = inks(container);
  expect(faint.length).toBeGreaterThan(0);
  expect(faint).toEqual([...faint].sort((a, b) => b - a));

  now({ ...NONE, items: [answer("1", TEXT)], answers: 1, arrived: "1" });
  pass(48);
  // All has its place at once.
  expect(container.textContent).toBe(PLAIN);
  expect(container.querySelector("[data-item]")?.getAttribute("data-item")).toBe("1");
  pass(600);
  expect(isOver()).toBe(false);
  pass(220);
  expect(isOver()).toBe(true);
});

test("comes the same way when it arrives all at once", () => {
  const { container, now, isOver } = show(NONE);
  now({ ...NONE, items: [answer("1", "はい。")], answers: 1, arrived: "1" });
  pass(48);
  expect(container.textContent).toBe("はい。");
  expect(Math.min(...inks(container))).toBeLessThan(50);
  pass(900);
  expect(isOver()).toBe(true);
});

test("what was there when the conversation came in sight does not come again", () => {
  const over = { ...NONE, items: [answer("1", TEXT)], answers: 1, arrived: "1" };
  expect(show(over).isOver()).toBe(true);

  const { container, now } = show({ ...NONE, writing: "これは途中 ", answers: 1 });
  expect(container.textContent).toBe("これは途中");
  expect(inks(container)).toEqual([]);
  now({ ...NONE, writing: "これは途中 の返答 です", answers: 1 });
  pass(150);
  // Only what is new.
  expect(container.textContent.length).toBeGreaterThan(5);
  const [before, ...faint] = inks(container);
  expect(before).toBe(100);
  expect(faint.length).toBeGreaterThan(0);
  expect(faint.length).toBeLessThanOrEqual(container.textContent.length - 5);
});

test("what is there stays as it is when more comes after a while", () => {
  const { container, now } = show(NONE);
  now({ ...NONE, writing: "これは もう ある ", answers: 1 });
  pass(3000);
  expect(inks(container)).toEqual([]);
  now({ ...NONE, writing: "これは もう ある 文の 続き ", answers: 1 });
  pass(100);
  const run = container.querySelector<HTMLElement>("[data-run]")!;
  // All before the first stop is as that is, and the letters begin where those before end.
  const [, ink, x] = /to right, rgb\(0 0 0 \/ ([\d.]+)%\) ([\d.]+)px/.exec(maskOf(run))!;
  expect([ink, x]).toEqual(["100.0", "90.0"]);
});

test("the next answer begins anew, and has the one before it be there", () => {
  const { container, now, isOver } = show(NONE);
  for (const [at, time] of [100, 900].entries()) {
    const id = String(at);
    const first = { ...NONE, items: [answer(id, TEXT)], answers: 2 * at + 1, arrived: id };
    now(first);
    pass(time);
    expect(isOver()).toBe(time === 900);
    now({ ...first, writing: "次の返答 ", answers: 2 * at + 2, arrived: null });
    pass(100);
    expect(container.querySelector("[data-item]")).toBeNull();
    expect("次の返答".startsWith(container.textContent)).toBe(true);
    // Its first letter too comes as faint as any.
    expect(inks(container)).toHaveLength(container.textContent.length);
    expect(Math.max(...inks(container))).toBeLessThan(100);
  }
});

test("leaves nothing faint when it no longer draws it", () => {
  const text = "- 一つ\n- 二つ\n\n終わりです。";
  const end = (after: (now: (talk: Partial<Talk>) => void, over: Partial<Talk>) => void) => {
    const { container, now } = show(NONE);
    const over = { ...NONE, items: [answer("1", text)], answers: 1, arrived: "1" };
    now(over);
    pass(100);
    const runs = [...container.querySelectorAll<HTMLElement>("[data-run]")];
    const around = [...container.querySelectorAll<HTMLElement>("li")];
    expect(runs.some((run) => maskOf(run) !== "")).toBe(true);
    after(now, over);
    expect(runs.map(maskOf)).toEqual(runs.map(() => ""));
    expect(around.map(({ style }) => style.getPropertyValue("--shown"))).toEqual(["", ""]);
  };
  // The first letter of the next one can come later than that.
  end((now, over) => now({ ...over, writing: "次", answers: 2, arrived: null }));
  end((now, over) => now({ ...over, writing: "次の返答 ", answers: 2, arrived: null }));
  end(() => {
    setStill(true);
    act(() => onStill());
  });
});

test("what arrived while the window was hidden is there", () => {
  const { container, now } = show(NONE);
  now({ ...NONE, writing: "これは ", answers: 1 });
  pass(100);
  now({ ...NONE, writing: `これは ${"長い返答 ".repeat(20)}`, answers: 1 });
  // No picture is drawn meanwhile.
  vi.setSystemTime(Date.now() + 5000);
  const drawn = performance.now();
  vi.spyOn(performance, "now").mockImplementation(() => drawn + 5000);
  pass(48);
  expect(container.textContent).toBe(`これは ${"長い返答 ".repeat(20)}`.trim());
  expect(inks(container)).toEqual([]);
});

test("nothing around text shows before the text in it", () => {
  const { container, now } = show(NONE);
  const text =
    "- [x] 済み\n- 一つ\n\n> 引用\n\n---\n\n| あ | い |\n| - | - |\n| う | え |\n\n```\nlet a\n```";
  now({ ...NONE, items: [answer("1", text)], answers: 1, arrived: "1" });
  pass(48);
  expect(container.querySelector("hr")).not.toBeNull();
  for (let time = 0; time < 600; time += 48) {
    pass(48);
    for (const around of container.querySelectorAll<HTMLElement>(
      "li, blockquote, th, td, figure",
    )) {
      const run = around.querySelector<HTMLElement>("[data-run]")!;
      const first = /\/ ([\d.]+)%/.exec(maskOf(run))?.[1] ?? "100";
      const shown = around.style.getPropertyValue("--shown") || "100%";
      expect(parseFloat(shown)).toBeLessThanOrEqual(Number(first));
    }
  }
});

test("moves nothing with Reduce Motion, and still waits for what may look different", () => {
  setStill(true);
  const { container, now, isOver } = show(NONE);
  now({ ...NONE, writing: "これは **太字 です", answers: 1 });
  expect(container.innerHTML).toContain("<strong>");
  expect(container.textContent).toBe("これは 太字 で");
  expect(inks(container)).toEqual([]);
  now({ ...NONE, writing: "| あ | い |", answers: 1 });
  expect(container.textContent).toBe("");
  now({ ...NONE, items: [answer("1", TEXT)], answers: 1, arrived: "1" });
  expect(isOver()).toBe(true);
});

test("is all there once the user has less move", () => {
  const { now, isOver } = show(NONE);
  now({ ...NONE, items: [answer("1", TEXT)], answers: 1, arrived: "1" });
  pass(100);
  expect(isOver()).toBe(false);
  setStill(true);
  act(() => onStill());
  expect(isOver()).toBe(true);
  setStill(false);
  act(() => onStill());
  expect(isOver()).toBe(true);
});
