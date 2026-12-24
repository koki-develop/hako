import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import {
  callsOf,
  copied,
  Copied,
  HEIGHT,
  hold,
  last,
  openHistory,
  pass,
  press,
  rows,
  rust,
  selected,
  settle,
  standInForRust,
  start,
  tell,
  texts,
  turn,
  type,
  whole,
} from "./testing";

beforeEach(standInForRust);

test("shows nothing of the clip before while the one selected is read", async () => {
  await openHistory();
  const release = hold("read_clip");

  await press({ key: "ArrowDown" });
  expect(whole()).toBe("");
  await press({ key: "ArrowDown" });

  await release();
  expect(whole()).toBe(texts[2]);
});

test("keeps the whole of the selected clip when that of the one before is read late", async () => {
  await openHistory();
  const release = hold("read_clip");
  await press({ key: "ArrowDown" });
  rust.held.clear();
  await press({ key: "ArrowDown" });
  expect(whole()).toBe(texts[2]);

  await release();

  expect(whole()).toBe(texts[2]);
});

test("starts over when more is typed, and marks what was found", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });

  await type("件");

  expect(rows()).toEqual(["見積の件です"]);
  expect(selected()).toBe("見積の件です");
  expect(document.querySelector("mark")?.textContent).toBe("件");
  expect(whole()).toBe("見積の件です");
});

test("marks what was found after letters that take two places", async () => {
  rust.history = [copied(1, "😀👍 見積です")];
  await openHistory();
  await type("見積");

  expect(document.querySelector("mark")?.textContent).toBe("見積");
  expect(whole()).toBe("😀👍 見積です");
});

test("keeps the whole in sight while what is found in it changes", async () => {
  await openHistory();
  await type("金");
  const release = hold("read_clip");

  await type("金曜");
  expect(whole()).toBe(texts[0]);

  await release();
  expect(document.querySelector("mark")?.textContent).toBe("金曜");
});

test("ignores what an earlier text finds when that comes after what the latest does", async () => {
  await openHistory();
  const release = hold("search_clips");
  await type("git");
  rust.held.clear();
  await type("件");
  expect(rows()).toEqual(["見積の件です"]);

  await release();

  expect(rows()).toEqual(["見積の件です"]);
});

test("marks what was found in the parts of a long text that WebKit lays out", async () => {
  rust.history = [copied(1, `見積\n${"行\n".repeat(200)}見積`)];
  await openHistory();
  await type("見積");
  rust.history[0].whole = {
    kind: "text",
    text: rust.history[0].text,
    marks: [0, rust.history[0].text.length - 2].map((start) => ({ start, end: start + 2 })),
  };
  await tell("clips-changed");
  const parts = document.querySelectorAll(".part");
  const marks = () => Array.from(parts, (part) => part.querySelectorAll("mark").length);
  const lay = (part: Element, skipped: boolean) =>
    act(async () => {
      const event = new Event("contentvisibilityautostatechange");
      part.dispatchEvent(Object.assign(event, { skipped }));
    });
  expect(parts.length).toBeGreaterThan(2);
  expect(marks().slice(0, 1)).toEqual([1]);
  expect(marks().slice(-1)).toEqual([0]);

  await lay(parts[parts.length - 1], false);
  expect(marks().slice(-1)).toEqual([1]);

  await lay(parts[parts.length - 1], true);
  expect(marks().slice(-1)).toEqual([0]);
  expect(whole()).toBe(rust.history[0].text);
});

test("scrolls the whole by a page, with the selection where it is", async () => {
  await openHistory();
  const region = screen.getByRole("region");
  vi.spyOn(region, "clientHeight", "get").mockReturnValue(200);
  const scrolled: number[] = [];
  region.scrollBy = (_x?: unknown, y?: number) => void scrolled.push(y ?? 0);

  expect(await press({ key: "PageDown" })).toBe(false);
  expect(await press({ key: "PageUp" })).toBe(false);

  expect(scrolled).toEqual([180, -180]);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("scrolls what is only wider than its window to the side", async () => {
  await openHistory();
  const region = screen.getByRole("region");
  const sizes = { clientHeight: 200, scrollHeight: 200, clientWidth: 400, scrollWidth: 1200 };
  for (const [name, size] of Object.entries(sizes)) {
    vi.spyOn(region, name as keyof typeof sizes, "get").mockReturnValue(size);
  }
  const scrolled: unknown[] = [];
  region.scrollBy = (...by: unknown[]) => void scrolled.push(by);

  await press({ key: "PageDown" });
  await press({ key: "PageUp" });

  expect(scrolled).toEqual([
    [360, 0],
    [-360, 0],
  ]);
});

type Picture = { address: string | null; width: number; height: number };

function picture(id: number | null, width = 1512, height = 982): Picture {
  return { address: id === null ? null : `clipboard://localhost/image/${id}`, width, height };
}

function images(id: number, ...pictures: Picture[]): Copied {
  return {
    ...copied(id, ""),
    row: { kind: "images", picture: pictures[0], others: pictures.length - 1 },
    whole: { kind: "images", pictures },
  };
}

const inRow = () => document.querySelector<HTMLImageElement>(".hit-picture img")?.src;

const inWhole = () =>
  Array.from(document.querySelectorAll<HTMLImageElement>(".whole img")).map((image) => image.src);

test("shows an image small in its row with its size, and larger beside the list", async () => {
  rust.history = [images(5, picture(7)), copied(4, "text")];
  await openHistory();

  expect(rows()).toEqual(["1512 × 982", "text"]);
  expect(inRow()).toBe("clipboard://localhost/image/7");
  expect(inWhole()).toEqual(["clipboard://localhost/image/7"]);

  await press({ key: "ArrowDown" });
  expect(whole()).toBe("text");
  expect(inWhole()).toEqual([]);
});

test("shows one of the images copied at once in the row, and all of them beside the list", async () => {
  rust.history = [images(5, picture(7), picture(8), picture(9))];
  await openHistory();

  expect(rows()).toEqual(["1512 × 982 ほか 2 件"]);
  expect(inWhole()).toHaveLength(3);
});

test("shows an image as large as it fits, and smaller where another follows it", async () => {
  rust.history = [images(5, picture(7)), images(4, picture(8), picture(9))];
  await openHistory();
  const sizes = () =>
    Array.from(document.querySelectorAll<HTMLElement>(".picture"), ({ style }) => [
      style.width,
      style.aspectRatio,
    ]);
  expect(sizes()).toEqual([["388px", "388 / 252"]]);

  await press({ key: "ArrowDown" });
  expect(sizes()).toEqual([
    ["326px", "326 / 212"],
    ["326px", "326 / 212"],
  ]);
});

test("begins at the start of images when one of them is wider than its window", async () => {
  rust.history = [images(5, picture(7), picture(8, 4000, 100)), images(4, picture(9))];
  await openHistory();
  const isWide = () => document.querySelector(".pictures")?.classList.contains("wide");
  expect(isWide()).toBe(true);

  await press({ key: "ArrowDown" });
  expect(isWide()).toBe(false);
});

test("has a frame in the place of an image until its picture is made", async () => {
  rust.history = [images(5, picture(null))];
  await openHistory();
  const frame = () => document.querySelector<HTMLElement>(".picture");
  const size = frame()?.style.cssText;

  expect(rows()).toEqual(["1512 × 982"]);
  expect(document.querySelectorAll(".without-picture")).toHaveLength(2);

  rust.history = [images(5, picture(7))];
  await tell("clips-changed");

  expect(inRow()).toBe("clipboard://localhost/image/7");
  expect(inWhole()).toHaveLength(1);
  expect(document.querySelectorAll(".without-picture")).toHaveLength(0);
  expect(frame()?.style.cssText).toBe(size);
});

test("has the picture of an image that was made while the page turned", async () => {
  rust.history = [images(5, picture(null))];
  await start();
  const release = hold("read_clip");
  await turn("clipboard", 1);

  rust.history = [images(5, picture(7))];
  await tell("clips-changed");
  await release();

  expect(inRow()).toBe("clipboard://localhost/image/7");
  expect(inWhole()).toEqual(["clipboard://localhost/image/7"]);
});

test("has the frame again when the picture cannot be shown", async () => {
  rust.history = [images(5, picture(7))];
  await openHistory();

  await act(async () => {
    document.querySelectorAll("img").forEach((image) => fireEvent.error(image));
  });

  expect(document.querySelectorAll(".without-picture")).toHaveLength(2);
});

test("shows no image of a clip that the selection has left", async () => {
  rust.history = [images(5, picture(7)), images(4, picture(8)), images(3, picture(9))];
  await openHistory();
  const release = hold("read_clip");

  await press({ key: "ArrowDown" });
  expect(inWhole()).toEqual([]);
  await press({ key: "ArrowDown" });
  expect(inWhole()).toEqual([]);

  await release();
  expect(inWhole()).toEqual(["clipboard://localhost/image/9"]);
});

// The page has asked for its pictures, and they come.
async function load() {
  await act(async () => {
    document.querySelectorAll("img").forEach((image) => fireEvent.load(image));
  });
  await settle();
}

test("says that it has turned once the pictures are there, and does not wait long for them", async () => {
  rust.history = [images(5, picture(7))];
  await start();
  await turn("clipboard", 1);
  expect(callsOf("launcher_turned")).toEqual([]);

  await load();
  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: HEIGHT, below: 0 }]);

  await turn("items", 2);
  await turn("clipboard", 3);
  expect(callsOf("launcher_turned")).toHaveLength(2);
  await pass(100);
  expect(last("launcher_turned")).toEqual({ round: 3, height: HEIGHT, below: 0 });
});

function files(id: number, ...names: string[]): Copied {
  const icon = "clipboard://localhost/file/light/56/pdf";
  const each = names.map((name) => ({ name, marks: [], icon, folder: "~/Desktop" }));
  return {
    ...copied(id, names.join("\n")),
    row: { kind: "files", name: names[0], icon, others: names.length - 1 },
    whole: { kind: "files", files: each },
  };
}

// ---- Images and files

// Until a clip was selected this long nobody looks for its files.
const REST = 150;

test("shows a file with its icon and the folder it was in", async () => {
  rust.history = [files(5, "見積書.pdf")];
  rust.places.set(5, [{ name: "見積書.pdf", folder: "~/Desktop" }]);
  await openHistory();

  expect(rows()).toEqual(["見積書.pdf"]);
  expect(whole()).toBe("見積書.pdf~/Desktop");
  await pass(REST);
  expect(callsOf("find_files")).toEqual([{ id: 5 }]);
  expect(whole()).toBe("見積書.pdf~/Desktop");
});

test("shows where a file is now, by the name it has now", async () => {
  rust.history = [files(5, "見積書.pdf")];
  rust.places.set(5, [{ name: "見積書 2.pdf", folder: "~/Documents/見積" }]);
  await openHistory();

  await pass(REST);
  expect(whole()).toBe("見積書 2.pdf~/Documents/見積");
});

test("says that a file is gone, and makes its row faint", async () => {
  rust.history = [files(5, "議事録.pdf"), copied(4, "text")];
  rust.places.set(5, [null]);
  await openHistory();
  expect(rows()).toEqual(["議事録.pdf", "text"]);
  expect(document.querySelectorAll(".hit .gone, .hit-others")).toHaveLength(0);

  await pass(REST);
  expect(whole()).toBe("ファイルがありません~/Desktop");
  expect(rows()).toEqual(["議事録.pdfファイルがありません", "text"]);

  // It stays so once another is selected.
  await press({ key: "ArrowDown" });
  expect(document.querySelectorAll(".hit .gone")).toHaveLength(1);
});

test("lists the files copied at once, and makes the ones that are gone faint", async () => {
  rust.history = [files(5, "a.pdf", "b.pdf", "c.pdf")];
  rust.places.set(5, [
    { name: "a.pdf", folder: "~/Desktop" },
    null,
    { name: "d.pdf", folder: "~" },
  ]);
  await openHistory();

  expect(rows()).toEqual(["a.pdf ほか 2 件"]);
  expect(whole()).toBe("a.pdfb.pdfc.pdf");
  await pass(REST);
  expect(whole()).toBe("a.pdfb.pdfファイルがありませんd.pdf");
  expect(rows()).toEqual(["a.pdf ほか 2 件ないファイルがあります"]);
  expect(document.querySelectorAll(".file.gone")).toHaveLength(1);
});

test("looks for the files of a clip the selection rests on, and of no other", async () => {
  rust.history = [files(5, "a"), files(4, "b"), files(3, "c"), copied(2, "text")];
  rust.places.set(3, [null]);
  await openHistory();
  await pass(REST - 1);
  await press({ key: "ArrowDown" });
  await pass(REST - 1);
  await press({ key: "ArrowDown" });

  await pass(REST);
  expect(whole()).toContain("ファイルがありません");

  expect(callsOf("find_files")).toEqual([{ id: 3 }]);
});

test("leaves a file where it was when nobody can tell where it is", async () => {
  rust.history = [files(5, "a.pdf")];
  rust.failing.add("find_files");
  await openHistory();

  await pass(REST);
  expect(callsOf("find_files")).toHaveLength(1);
  expect(whole()).toBe("a.pdf~/Desktop");
});
