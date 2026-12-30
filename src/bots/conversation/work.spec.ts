import { expect, test } from "vitest";

import type { Item, Passed, What } from "../backend";
import { beganAt, duration, firstLine, saying, workedFor, workOf } from "./work";

const AT = "2026-12-24T00:00:00Z";
const item = (id: string, what: What, at: string | null = AT): Item => ({ id, at, what });
const said = item("said", { type: "said", parts: [] });
const told = item("told", { type: "told", text: "" }, null);
const step = (id: string, ended: string | null) =>
  item(id, {
    type: "step",
    tool: { type: "run", command: id },
    end: ended
      ? { at: ended, outcome: "done", created: false, added: 0, removed: 0, output: false }
      : null,
  });

type Now = { writes: boolean; atWork: boolean; compacting: string | null; wentOn: number };

function work(
  items: Item[],
  { writes = false, atWork = true, compacting = null, wentOn = 0 }: Partial<Now> = {},
) {
  return workOf(
    {
      bot: "a",
      title: null,
      items,
      writing: "",
      answers: 0,
      arrived: null,
      came: {},
      compacting,
      state: { type: "idle" },
      queue: [],
      held: null,
      runs: { chosen: { model: null, effort: null }, now: null, models: [] },
      offers: 0,
      asking: [],
      known: [],
      awaits: [],
      whole: true,
      wentOn,
    },
    atWork,
    writes,
  );
}

test("says no seconds of the work of a worker that took minutes", () => {
  const seconds = (count: number) => workedFor(count * 1000);
  expect([2, 59, 60, 72, 600, 3900].map(seconds)).toEqual([
    null,
    "59秒",
    "1分",
    "1分",
    "10分",
    "1時間5分",
  ]);
});

test("says how long something took, the shorter the less it matters", () => {
  const seconds = (count: number) => duration(count * 1000);
  expect([2.9, 3, 59, 60, 72, 599, 600, 3599, 3600, 3900].map(seconds)).toEqual([
    null,
    "3秒",
    "59秒",
    "1分",
    "1分12秒",
    "9分59秒",
    "10分",
    "59分",
    "1時間",
    "1時間5分",
  ]);
});

test("does not count how long the user took to allow it", () => {
  const wentOn = Date.parse(AT) + 60_000;
  expect(work([said, step("a", null)], { wentOn })).toMatchObject({ since: wentOn });
  const plan = item("plan", { type: "plan", text: "", reply: "approved" });
  expect(work([said, plan], { wentOn })).toMatchObject({ since: wentOn });
});

test("is the last thing that goes on, from when it began", () => {
  const since = Date.parse(AT);
  expect(work([said])).toMatchObject({ asked: true, tool: null, since });
  const two = work([said, step("ls", null), step("cat", null)]);
  expect(two).toMatchObject({ id: "cat", asked: false, since });
  expect(work([said, step("ls", null), step("cat", AT)])?.id).toBe("ls");
  const thinks = work([said, step("ls", "2026-12-24T00:00:09Z")]);
  expect(thinks).toMatchObject({ tool: null, asked: false, since: since + 9000 });
});

test("makes the conversation shorter before it goes on, which is not counted then", () => {
  const compacts = work([said, step("ls", null)], { compacting: "2026-12-24T00:00:05Z" });
  expect(compacts).toMatchObject({ asked: false, since: Date.parse(AT) + 5000 });
  expect(saying(compacts!.tool!)).toEqual({ code: "", rest: "コンテキストを圧縮しています" });
  expect(work([said], { compacting: AT, atWork: false })).toBeNull();

  // It could not, and leaves no line of it.
  const wentOn = Date.parse(AT) + 40_000;
  expect(work([said], { wentOn })).toMatchObject({ tool: null, since: wentOn });
});

test("edits a file that is there already", () => {
  const file = (id: string, type: "read" | "write", end: null | "done" | "failed") =>
    item(id, {
      type: "step",
      tool: { type, path: "/a" },
      end: end && { at: AT, outcome: end, created: false, added: 0, removed: 0, output: false },
    });
  expect(work([said, file("1", "write", null)])?.tool?.type).toBe("write");
  expect(work([said, file("1", "read", "failed"), file("2", "write", null)])?.tool?.type).toBe(
    "write",
  );
  expect(work([said, file("1", "read", "done"), file("2", "write", null)])?.tool?.type).toBe(
    "edit",
  );
});

test("is nothing while an answer comes in sight, or when there is nothing to do", () => {
  expect(work([said], { writes: true })).toBeNull();
  expect(work([said], { atWork: false })).toBeNull();
});

test("says of a command that it has more lines", () => {
  expect(firstLine(" ls\npwd ")).toEqual({ code: "ls", goesOn: true });
  expect(firstLine("ls\n\n")).toEqual({ code: "ls" });
  expect(saying({ type: "run", command: "ls\npwd" })).toEqual({
    code: "ls",
    goesOn: true,
    rest: "",
  });
});

test("says the name of what it works on", () => {
  const words = (tool: Parameters<typeof saying>[0]) => {
    const { code, rest } = saying(tool);
    return `${code} ${rest}`;
  };
  expect(words({ type: "run", command: "cargo test \\\n  --lib" })).toBe("cargo test \\ ");
  expect(words({ type: "note", path: "/k/a.md" })).toBe(" メモを更新しています");
  expect(words({ type: "memory", path: "/m/rule.md" })).toBe(" メモリーを更新しています");
  expect(words({ type: "edit", path: "/a/launcher.rs" })).toBe("launcher.rs を編集しています");
  expect(words({ type: "write", path: "b.md" })).toBe("b.md を作成しています");
  expect(words({ type: "fetch", url: "https://a.example/b" })).toBe("a.example を読み取っています");
  expect(words({ type: "fetch", url: "?" })).toBe("? を読み取っています");
});

test("what a Bot says to its worker begins something as what the user says does", () => {
  const message = (did: Passed["did"]) =>
    item("told", { type: "message", bot: "b", name: "", did, request: "r", output: true }, null);
  for (const asks of [told, message("received")]) {
    expect(work([step("a", null), asks])).toEqual({
      id: "after-told",
      since: null,
      tool: null,
      asked: true,
    });
  }
  // The step goes on.
  expect(work([step("a", null), message("gotReply")])).toMatchObject({ id: "a", asked: false });
});

test("says when something of a schedule began, and which time it was for when it was late", () => {
  const due = "2026-12-30T09:00";
  // On the clock of the user, as the time that it was for.
  const at = (time: string) => new Date(time).toISOString();
  expect(beganAt(at("2026-12-30T09:00:41"), due)).toBe("12/30 9:00");
  expect(beganAt(at("2026-12-30T09:04:59"), due)).toBe("12/30 9:00");
  expect(beganAt(at("2026-12-30T09:05"), due)).toBe("12/30 9:05（9:00 の分）");
  expect(beganAt(at("2026-12-31T00:03"), "2026-12-30T23:50")).toBe(
    "12/31 0:03（12/30 23:50 の分）",
  );
  expect(beganAt(null, due)).toBe("12/30 9:00");
});

test("thinks of what a schedule had it begin with", () => {
  const what: What = { type: "scheduled", name: "a", due: "2026-12-30T09:00", output: true };
  expect(work([item("a", what)])?.asked).toBe(true);
});
