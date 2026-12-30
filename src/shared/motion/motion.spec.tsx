import { act, render, screen } from "@testing-library/react";
import { StrictMode, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import {
  actions,
  atOnce,
  type Comes,
  cover,
  fold,
  isMoving,
  menu,
  scrollTo,
  settle,
  whenStill,
} from "./motion";
import { moves } from "./testing";
import { useComing } from "./useComing";

let page: ReturnType<typeof moves>;

beforeEach(() => {
  page = moves();
  Element.prototype.scrollIntoView = () => {};
});

afterEach(() => settle());

/** What React took out is put back once it is done. */
const show = async (what: () => void) => {
  await act(async () => what());
};

let setRows: (rows: string[]) => void;
function List({ comes = fold, first = ["a"], isReady = true }) {
  const [rows, set] = useState(first);
  setRows = set;
  const ref = useComing(comes as Comes, isReady);
  return (
    <ul>
      {rows.map((row) => (
        <li key={row} ref={ref} id={row} role="option" aria-selected={false}>
          {row}
        </li>
      ))}
    </ul>
  );
}

const words = () => [...document.querySelectorAll("li")].map(({ textContent }) => textContent);
const parts = () => screen.queryAllByRole("option").map(({ textContent }) => textContent);

test("what was there as a page showed does not move, and what comes later does", async () => {
  render(<List />);
  expect(page.all).toEqual([]);

  await show(() => setRows(["a", "b"]));
  expect(page.coming().map(({ textContent }) => textContent)).toEqual(["b"]);
});

test("nothing moves while a page still gets ready", async () => {
  render(<List isReady={false} />);
  await show(() => setRows(["a", "b"]));
  expect(page.all).toEqual([]);
});

test("what goes stays in its place for a moment, and is no part of the page", async () => {
  render(<List first={["a", "b", "c"]} />);
  await show(() => setRows(["a", "c"]));

  expect(words()).toEqual(["a", "b", "c"]);
  expect(parts()).toEqual(["a", "c"]);
  const [gone] = page.going() as HTMLElement[];
  expect(gone.textContent).toBe("b");
  expect(gone.inert).toBe(true);
  expect(gone.id).toBe("");
  expect(gone.getAttribute("aria-hidden")).toBe("true");

  await page.ends();
  expect(words()).toEqual(["a", "c"]);
});

test("of a long text only its frame is seen going, as to lay it out again takes long", async () => {
  render(<List first={["a", "b".repeat(20_000)]} />);
  await show(() => setRows(["a"]));
  const [gone] = page.going();
  expect(gone.textContent).toBe("");
  await page.ends();
  expect(words()).toEqual(["a"]);
});

test("the page changes on at once while something goes", async () => {
  render(<List first={["a", "b", "c", "d"]} />);
  await show(() => setRows(["b", "c", "d"]));
  await show(() => setRows(["c", "d"]));
  await show(() => setRows(["d", "e"]));

  expect(parts()).toEqual(["d", "e"]);
  await page.ends();
  expect(words()).toEqual(["d", "e"]);
});

test("what comes again while it goes takes its place", async () => {
  render(<List first={["a", "b"]} />);
  await show(() => setRows(["a"]));
  expect(page.going()).toHaveLength(1);

  await show(() => setRows(["a", "b"]));
  expect(page.going()).toEqual([]);
  expect(words()).toEqual(["a", "b"]);
});

test("nothing is left of a page that goes with what goes in it", async () => {
  const { unmount } = render(<List first={["a", "b"]} />);
  await show(() => setRows(["a"]));
  unmount();
  await page.ends();
  expect(words()).toEqual([]);
  expect(isMoving()).toBe(false);
});

test("nothing moves with Reduce Motion", async () => {
  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  render(<List first={["a", "b"]} />);
  await show(() => setRows(["b", "c"]));
  expect(words()).toEqual(["b", "c"]);
  expect(page.all).toEqual([]);
});

test("nothing is seen going of what is taken out at once", async () => {
  render(<List first={["a", "b", "c"]} />);
  await show(() => setRows(["a", "b"]));
  // What went before, too.
  await show(() => atOnce(() => flushSync(() => setRows(["a"]))));
  expect(words()).toEqual(["a"]);
  expect(isMoving()).toBe(false);
});

test("a page that gets out of sight has nothing that still goes", async () => {
  render(<List first={["a", "b"]} />);
  await show(() => setRows(["a"]));
  vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  document.dispatchEvent(new Event("visibilitychange"));
  expect(words()).toEqual(["a"]);
});

test("tells once nothing moves any more", async () => {
  render(<List first={["a", "b"]} />);
  await show(() => setRows(["a"]));
  let isStill = false;
  void whenStill().then(() => {
    isStill = true;
  });
  await Promise.resolve();
  expect(isStill).toBe(false);
  await page.ends();
  await vi.waitFor(() => expect(isStill).toBe(true));
});

let setOpen: (open: string | null) => void;
function Over({ opens }: { opens: (el: HTMLElement) => () => void }) {
  const [open, set] = useState<string | null>(null);
  setOpen = set;
  return <main>{open && <Box key={open} name={open} opens={opens} />}</main>;
}
function Box({ name, opens }: { name: string; opens: (el: HTMLElement) => () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => opens(ref.current!), [opens]);
  return (
    <div ref={ref} role="menu">
      <p>{name}</p>
    </div>
  );
}

test("a menu opens and closes, and another one does not wait for it", async () => {
  render(<Over opens={menu} />);
  await show(() => setOpen("a"));
  expect(page.coming()).toEqual([screen.getByRole("menu")]);

  await show(() => setOpen("b"));
  expect(screen.getByRole("menu").textContent).toBe("b");
  expect(page.going().map(({ textContent }) => textContent)).toEqual(["a"]);
  await page.ends();
  expect(document.querySelectorAll("main > div")).toHaveLength(1);
});

test("it opens once in development, where React tries each effect twice", async () => {
  render(
    <StrictMode>
      <Over opens={menu} />
    </StrictMode>,
  );
  await show(() => setOpen("a"));
  expect(page.going()).toEqual([]);
  await show(() => setOpen(null));
  expect(page.going()).toHaveLength(1);
});

test("one list of actions takes the place of another in the same frame", async () => {
  render(<Over opens={actions} />);
  await show(() => setOpen("a"));
  await page.ends();

  await show(() => setOpen("b"));
  expect(page.going()).toEqual([]);
  const [frame] = page.all;
  expect(frame.el).toBe(screen.getByRole("menu"));
  expect(Object.keys(frame.frames)).toContain("height");

  await show(() => setOpen(null));
  expect(page.going()).toHaveLength(1);
});

test("what covers a page goes over all of it", async () => {
  render(<Over opens={cover} />);
  await show(() => setOpen("a"));
  await show(() => setOpen(null));
  expect(page.going().map(({ parentElement }) => parentElement)).toEqual([document.body]);
});

test("a page that scrolls to something gets there, and stops as the user scrolls", async () => {
  const drawn: FrameRequestCallback[] = [];
  vi.stubGlobal("requestAnimationFrame", (draw: FrameRequestCallback) => drawn.push(draw));
  const scroller = document.createElement("div");
  scrollTo(scroller, () => {
    scroller.scrollTop = 100;
  });
  expect(scroller.scrollTop).toBe(0);
  drawn.shift()!(0);
  expect(scroller.scrollTop).toBe(100);

  scrollTo(scroller, () => {
    scroller.scrollTop = 200;
  });
  scroller.scrollTop = 40;
  drawn.shift()!(0);
  expect(scroller.scrollTop).toBe(40);
});
