import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import {
  actions,
  callsOf,
  COMMAND_K,
  HEIGHT,
  hold,
  images,
  input,
  last,
  openHistory,
  pass,
  picture,
  press,
  rows,
  rust,
  said,
  selected,
  settle,
  standInForRust,
  start,
  tell,
  texts,
  turn,
  type,
  whole,
} from "./clipboard/testing";

beforeEach(standInForRust);

test("starts with the items, and says of no turn", async () => {
  await start();
  await tell("launcher-shown");

  expect(input().placeholder).toBe("検索");
  expect(callsOf("launcher_turned")).toEqual([]);
});

test("turns to the history once it has the list and the whole of the latest, and says so with its height", async () => {
  await start();
  const release = hold("read_clip");

  await turn("clipboard", 1);
  expect(callsOf("launcher_turned")).toEqual([]);
  expect(document.body.textContent).not.toContain("金曜");

  await release();
  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: HEIGHT, below: 0 }]);
  await tell("launcher-shown");
  expect(input().placeholder).toBe("クリップボード履歴");
  expect(rows()).toEqual(["金曜の定例は 15 時から", "git fetch origin main", "見積の件です"]);
  expect(selected()).toBe("金曜の定例は 15 時から");
  expect(whole()).toBe(texts[0]);
  expect(document.activeElement).toBe(input());
});

test("turns back to every item, with its height and nothing of the history in the page", async () => {
  await openHistory();
  await type("見積");

  await tell("launcher-hidden");
  await turn("items", 2);

  expect(last("launcher_turned")).toEqual({ round: 2, height: 140, below: 0 });
  await tell("launcher-shown");
  expect(document.body.textContent).not.toContain("見積");
  expect(input().placeholder).toBe("検索");
  expect(rows()).toEqual(rust.apps);
  expect(document.activeElement).toBe(input());
});

test("does not turn to the history once it was asked to turn back", async () => {
  await start();
  const release = hold("first_clips");
  await turn("clipboard", 1);
  await turn("items", 2);

  await release();

  expect(callsOf("launcher_turned")).toEqual([{ round: 2, height: 140, below: 0 }]);
  expect(document.body.textContent).not.toContain("金曜");
});

test("turns to the history afresh each time", async () => {
  await openHistory();
  await type("見積");
  await press(COMMAND_K);
  await tell("launcher-hidden");
  await turn("items", 2);
  await turn("clipboard", 3);
  await tell("launcher-shown");

  expect(input().value).toBe("");
  expect(rows()).toHaveLength(3);
  expect(whole()).toBe(texts[0]);
  expect(actions()).toEqual([]);
});

test("turns in place without the text typed for the items, and back without the text typed for the history", async () => {
  await start();
  await tell("launcher-shown");
  await type("Num");
  const release = hold("first_clips");

  await turn("clipboard", 1);
  // Until then the items are there, and so is what they do.
  expect(rows()).toEqual(["Numbers"]);
  await press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ id: "app:/Numbers" }]);

  await release();
  expect(input().value).toBe("");
  expect(rows()).toHaveLength(3);
  await type("git");

  await turn("items", 2);
  expect(input().value).toBe("");
  expect(rows()).toEqual(rust.apps);
  expect(document.activeElement).toBe(input());
});

// Turns to the history as choosing it in the items does, with `text` typed there.
async function chooseHistory(text: string) {
  await start();
  await tell("launcher-shown");
  await type(text);
  await turn("clipboard", 1, true);
}

test("goes back from a history chosen in the items on Escape, to the text typed there", async () => {
  await chooseHistory("Num");
  expect(input().placeholder).toBe("クリップボード履歴");
  expect(input().value).toBe("");
  await type("git");

  expect(await press({ key: "Escape" })).toBe(false);
  expect(callsOf("leave_clipboard")).toHaveLength(1);
  expect(callsOf("hide_launcher")).toEqual([]);

  await turn("items", 2);
  expect(input().placeholder).toBe("検索");
  expect(input().value).toBe("Num");
  expect(rows()).toEqual(["Numbers"]);
  expect(document.activeElement).toBe(input());
  expect(document.body.textContent).not.toContain("git");
});

const backButton = () => screen.queryByRole("button", { name: "戻る" });

test("goes back by the button beside the input, which leaves the keyboard where it is", async () => {
  await chooseHistory("Num");
  const button = backButton();
  if (!button) throw new Error("no button to go back");

  // The page lets no press take the keyboard from the input.
  expect(fireEvent.mouseDown(button)).toBe(false);
  fireEvent.click(button);
  await settle();

  expect(callsOf("leave_clipboard")).toHaveLength(1);
  expect(document.activeElement).toBe(input());
});

test("tells assistive technology of the button only while the launcher is on the screen", async () => {
  await start();
  await turn("clipboard", 1, true);
  expect(backButton()).toBeNull();

  await tell("launcher-shown");
  expect(backButton()).not.toBeNull();
});

test("has no way back from a history that its hotkey opened", async () => {
  await openHistory();

  expect(backButton()).toBeNull();
  await press({ key: "Escape" });
  expect(callsOf("leave_clipboard")).toEqual([]);
});

test("leaves no text in the items once the launcher hides with a history chosen in them", async () => {
  await chooseHistory("Num");

  await tell("launcher-hidden");
  await turn("items", 2);
  await tell("launcher-shown");

  expect(input().value).toBe("");
  expect(rows()).toEqual(rust.apps);
});

test("does nothing on Escape held down, so that the screen it goes back to stays", async () => {
  await chooseHistory("Num");
  await press({ key: "Escape", repeat: true });
  expect(callsOf("leave_clipboard")).toEqual([]);

  await press({ key: "Escape" });
  await turn("items", 2);
  // The key is still down, and repeats in the input of the items.
  expect(await press({ key: "Escape", repeat: true })).toBe(false);
  expect(callsOf("hide_launcher")).toEqual([]);
  await press({ key: "Escape" });
  expect(callsOf("hide_launcher")).toHaveLength(1);
});

test("turns back to the top of the items, however far they were scrolled", async () => {
  await start();
  await turn("clipboard", 1);
  // The browser scrolls a list as far as it was once it is laid out again.
  const list = document.querySelector(".hits");
  if (!list) throw new Error("no list");
  list.scrollTop = 600;

  await turn("items", 2);

  expect(list.scrollTop).toBe(0);
});

test("keeps the window as it is when the items change while the history shows", async () => {
  await openHistory();
  const before = document.body.textContent;
  rust.apps = ["Numbers"];

  await tell("items-changed");

  expect(last("resize_launcher")).toEqual({ height: 140, below: 0 });
  expect(callsOf("resize_launcher")).toHaveLength(1);
  expect(screen.queryAllByRole("option")).toHaveLength(3);
  expect(before).toContain("金曜");

  // The items are the new ones once the page turns back.
  await turn("items", 2);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 100, below: 0 });
  expect(rows()).toEqual(["Numbers"]);
});

// Has the actions of the items below the launcher, 100 high and 8 under it.
async function openItemActions() {
  await start();
  await tell("launcher-shown");
  vi.mocked(Element.prototype.getBoundingClientRect).mockImplementation(function (this: Element) {
    if (this.classList.contains("actions")) return DOMRect.fromRect({ y: 148, height: 100 });
    return DOMRect.fromRect({ height: this.querySelector(".clipboard") ? HEIGHT : 140 });
  });
  await press(COMMAND_K);
  expect(last("resize_launcher")).toEqual({ height: 140, below: 109 });
}

test.each(["clipboard", "uninstall"] as const)(
  "has no room left below the launcher before it draws another screen: %s",
  async (to) => {
    await openItemActions();
    const release = hold("resize_launcher");

    // Its hotkey opens the history over the actions, and an action asks to uninstall.
    await turn(to, 1, to === "uninstall");
    expect(last("resize_launcher")).toEqual({ height: 140, below: 0 });
    expect(actions()).toEqual([]);
    expect(input().placeholder).toBe("検索");
    expect(callsOf("launcher_turned")).toEqual([]);

    await release();
    expect(last("launcher_turned")).toMatchObject({ round: 1, below: 0 });
  },
);

test("runs nothing with a key pressed while the window gives up the room for the actions", async () => {
  await openItemActions();
  const release = hold("resize_launcher");
  await turn("uninstall", 1, true);

  await press({ key: "Enter" });
  await press(COMMAND_K);
  await release();
  await turn("items", 2);

  expect(callsOf("run_item")).toEqual([]);
  expect(actions()).toEqual([]);
  // The keys do what they are for again.
  await press({ key: "Enter" });
  expect(callsOf("run_item")).toHaveLength(1);
});

test("keeps the room for the actions when a turn is called off before it", async () => {
  await openItemActions();
  hold("first_clips");
  await turn("clipboard", 1);
  await turn("items", 2);

  expect(actions()).not.toEqual([]);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 140, below: 109 });
});

test.each([
  ["clipboard", "first_clips"],
  ["uninstall", "read_uninstall"],
] as const)(
  "leaves the items as they are when a turn that was called off has what it waited for: %s",
  async (to, command) => {
    await openItemActions();
    const release = hold(command);
    await turn(to, 1);
    await turn("items", 2);

    await release();

    expect(actions()).not.toEqual([]);
    expect(callsOf("launcher_turned")).toEqual([{ round: 2, height: 140, below: 109 }]);
  },
);

test.each(["clipboard", "uninstall"] as const)(
  "does not turn once it was called off while the window gave up the room for the actions: %s",
  async (to) => {
    await openItemActions();
    const release = hold("resize_launcher");
    await turn(to, 1);
    await turn("items", 2);

    await release();

    expect(input().placeholder).toBe("検索");
    expect(screen.queryByRole("group")).toBeNull();
    expect(callsOf("launcher_turned").map(({ round }) => round)).toEqual([2]);
  },
);

test("leaves the size of the items to the turn back to them, and sizes the window from then on", async () => {
  await openHistory();
  rust.apps = ["Numbers"];
  await tell("items-changed");
  expect(callsOf("resize_launcher")).toHaveLength(1);

  await turn("items", 2);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 100, below: 0 });
  expect(callsOf("resize_launcher")).toHaveLength(1);

  rust.apps = ["Numbers", "カレンダー", "メモ"];
  await tell("items-changed");
  expect(callsOf("resize_launcher").slice(1)).toEqual([{ height: 180, below: 0 }]);
});

test("tells assistive technology of the history only while it is on the screen", async () => {
  await start();
  await turn("clipboard", 1);
  expect(screen.queryAllByRole("option")).toEqual([]);
  expect(screen.queryByRole("region")).toBeNull();
  expect(input().hasAttribute("aria-activedescendant")).toBe(false);

  await tell("launcher-shown");
  expect(input().getAttribute("aria-activedescendant")).toBe(
    screen.getByRole("option", { selected: true }).id,
  );

  await tell("launcher-hidden");
  expect(screen.queryAllByRole("option")).toEqual([]);
  expect(input().hasAttribute("aria-activedescendant")).toBe(false);
});

test("has the keyboard in the input of the history each time the launcher shows with it", async () => {
  await openHistory();
  input().blur();

  await tell("launcher-shown");

  expect(document.activeElement).toBe(input());
});

test("shows without the history when it takes long to read, and lists it once it is read", async () => {
  rust.state = "reading";
  await openHistory();
  expect(callsOf("launcher_turned")).toHaveLength(1);
  expect(rows()).toEqual([]);
  expect(said()).toBe("");

  rust.state = "read";
  await tell("clips-changed");

  expect(rows()).toHaveLength(3);
  expect(whole()).toBe(texts[0]);
});

test("lists a history that was read while the page turned", async () => {
  rust.state = "reading";
  await start();
  const release = hold("first_clips");
  await turn("clipboard", 1);
  rust.state = "read";
  await tell("clips-changed");
  await release();

  await tell("launcher-shown");
  expect(rows()).toHaveLength(3);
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
