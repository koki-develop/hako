import { act, render } from "@testing-library/react";
import { useState } from "react";
import { beforeEach, expect, test, vi } from "vitest";

import { slide } from "./slide";
import { moves } from "./testing";
import { useComing } from "./useComing";

// How high each part is. jsdom lays nothing out.
const HIGH = 20;
let page: ReturnType<typeof moves>;

/** Lays the parts of the page out below each other, but for what takes no room. */
function layOut() {
  const isOut = ({ style }: HTMLElement) => style.position === "absolute";
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const column = document.querySelector(".column")!;
    if (!column.contains(this) || this === column) return new DOMRect(0, 0, 100, 0);
    const before = [...column.children].slice(0, [...column.children].indexOf(this));
    const y = before.filter((el) => !isOut(el as HTMLElement)).length * HIGH;
    return new DOMRect(0, y, 100, HIGH);
  });
}

beforeEach(() => {
  page = moves();
  layOut();
});

let setParts: (parts: string[]) => void;
function Column({ first }: { first: string[] }) {
  const [parts, set] = useState(first);
  setParts = set;
  const slides = useComing(slide);
  return (
    <div className="column" data-scrolled="">
      {parts.map((part) => (
        <div key={part} ref={slides}>
          {part}
        </div>
      ))}
    </div>
  );
}

const changes = (parts: string[]) => act(async () => setParts(parts));
/** From where each part goes to its place. */
const from = () =>
  Object.fromEntries(
    page.all.flatMap(({ el, frames }) =>
      frames.translate ? [[el.textContent, (frames.translate as string[])[0]]] : [],
    ),
  );

test("what is below something that opens goes down from where it was, and the rest stays", async () => {
  render(<Column first={["a", "c", "d"]} />);
  await changes(["a", "b", "c", "d"]);
  expect(from()).toEqual({ c: "0 -20px", d: "0 -20px" });
});

test("what is below something that closes comes up from where it was", async () => {
  render(<Column first={["a", "b", "c"]} />);
  await changes(["a", "c"]);
  expect(from()).toEqual({ c: "0 20px" });
  expect(page.going().map(({ textContent }) => textContent)).toEqual(["b"]);
});

test("more that comes and goes at once moves the rest once, by all of it", async () => {
  render(<Column first={["a", "b", "c", "d", "e"]} />);
  await changes(["a", "d", "e"]);
  expect(from()).toEqual({ d: "0 40px", e: "0 40px" });
  await page.ends();
  // The one goes above it and the other comes.
  await changes(["new", "a", "e"]);
  expect(from()).toEqual({ a: "0 -20px" });
});

test("a part that is far out of sight is left alone", async () => {
  vi.stubGlobal("innerHeight", 50);
  render(<Column first={["a", "c", "d", "e", "f"]} />);
  await changes(["a", "b", "c", "d", "e", "f"]);
  expect(from()).toEqual({ c: "0 -20px", d: "0 -20px" });
});

test("a long text comes in sight once the rest is out of its way, and is not cut", async () => {
  const long = "a".repeat(10_001);
  render(<Column first={["a", "c"]} />);
  await changes(["a", long, "c"]);
  const { frames } = page.all.find(({ el }) => el.textContent === long)!;
  expect(frames).toMatchObject({ opacity: [0, 0, 1], offset: [0, 0.9, 1] });
  expect(page.all.some(({ frames }) => frames.clipPath)).toBe(false);
});

test("what moves already goes on, and by this as well", async () => {
  render(<Column first={["a", "b", "c", "d"]} />);
  await changes(["a", "c", "d"]);
  await changes(["a", "d"]);
  expect(page.all.filter(({ el }) => el.textContent === "d")).toHaveLength(2);
});
