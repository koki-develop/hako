import { expect, test } from "vitest";

import type { End, Item, Tool, What } from "../backend";
import {
  counts,
  closedOne,
  isOpen,
  linesOf,
  NOTHING_OPEN,
  openedOne,
  partsOf,
  type Step,
  title,
  titleOfOne,
  toggled,
  took,
} from "./past";

const at = (seconds: number) => new Date(Date.UTC(2026, 11, 24) + seconds * 1000).toISOString();
let ids = 0;
const item = (what: What): Item => ({ id: `${++ids}`, at: at(0), what });
const step = (tool: Tool, end: Partial<End> | null = {}, from = 0): Step => {
  const done = { outcome: "done", created: false, added: 0, removed: 0, output: true } as const;
  const what = { type: "step", tool, end: end && { ...done, at: at(from + 1), ...end } } as const;
  return { id: `${++ids}`, at: at(from), what: what as Step["what"] };
};
const run = (command: string, end?: Partial<End> | null) => step({ type: "run", command }, end);
const edit = (path: string, end?: Partial<End>) => step({ type: "edit", path }, end);
const note = (path: string, end?: Partial<End>) => step({ type: "note", path }, end);
const memory = (path: string, end?: Partial<End>) => step({ type: "memory", path }, end);
const read = (path: string) => step({ type: "read", path });
const words = (...steps: Step[]) =>
  title(steps)
    .map((part) => ("code" in part ? `\`${part.code}\`` : part.text))
    .join("");

test("puts what goes on between two things said in one line", () => {
  const answer = item({ type: "answer", text: "はい", cut: false });
  const [one, two, three, runs] = [run("a"), read("b"), run("c"), run("d", null)];
  const skipped = run("e", { outcome: "notRun" });
  expect(partsOf([one, skipped, two, answer, runs, three])).toEqual([
    { type: "steps", id: one.id, steps: [one, two] },
    { type: "item", id: answer.id, item: answer },
    { type: "steps", id: runs.id, steps: [three] },
  ]);
  expect(partsOf([runs])).toEqual([]);

  // An edit that was stopped changed nothing, and a command may have.
  const stopped = [edit("a", { outcome: "stopped" }), run("a", { outcome: "stopped" })];
  expect(partsOf(stopped)).toMatchObject([{ id: stopped[0].id, steps: [stopped[1]] }]);
});

test("says what was done in one sentence", () => {
  expect(title([edit("a"), run("ls"), run("ls")])).toEqual([
    { code: "a" },
    { text: "を編集し、2件のコマンドを実行しました" },
  ]);
  const a = edit("/a/tray.rs");
  expect(words(a, edit("/a/tray.rs"))).toBe("`tray.rs`を編集しました");
  expect(words(a, edit("/b/tray.rs"), step({ type: "write", path: "c" }))).toBe(
    "3件のファイルを編集しました",
  );
  expect(words(run("ls\npwd"), run("cat a"))).toBe("2件のコマンドを実行しました");
  expect(words(a, run("ls"), read("b"))).toBe("`tray.rs`を編集し、1件のコマンドを実行しました");
  expect(words(read("/a/b.md"), read("/a/b.md"))).toBe("`b.md`を読み取りました");
  const search = step({ type: "search", pattern: "a.*" });
  expect(words(read("b"), read("c"), search, search)).toBe(
    "2件のファイルを読み取り、2回検索しました",
  );
  expect(words(read("b"), search)).toBe("`b`を読み取り、`a.*`を検索しました");
  const other = step({ type: "other", name: "TodoWrite" });
  expect(words(other, other)).toBe("2件のツールを使用しました");
  const fetched = step({ type: "fetch", url: "https://a.example/b" });
  const another = step({ type: "fetch", url: "https://b.example" });
  expect(words(fetched, another, other)).toBe("2件のページを読み取り、`TodoWrite`を使用しました");
});

test("says what each one did", () => {
  const one = (...steps: Step[]) =>
    titleOfOne(steps[0], steps)
      .map((part) => ("code" in part ? `\`${part.code}\`` : part.text))
      .join("");
  const several = run(" ls\npwd");
  expect(titleOfOne(several, [several])).toEqual([{ code: "ls", goesOn: true }]);
  expect(one(edit("/a/ui/index.ts"))).toBe("`index.ts`を編集しました");
  expect(one(edit("/a/ui/index.ts"), read("/a/index.ts"))).toBe("`ui/index.ts`を編集しました");
  const twins = ["/a/ui/index.ts", "/b/ui/index.ts", "index.ts"].map((path) => edit(path));
  expect(one(...twins)).toBe("`a/ui/index.ts`を編集しました");
  expect(one(twins[2], ...twins)).toBe("`index.ts`を編集しました");
  expect(words(twins[0], read("/index.ts"))).toBe("`ui/index.ts`を編集しました");
  expect(one(step({ type: "write", path: "a.md" }))).toBe("`a.md`を編集しました");
  expect(one(step({ type: "write", path: "a.md" }, { created: true }))).toBe(
    "`a.md`を作成しました",
  );
  expect(one(step({ type: "searchWeb", query: "tauri" }))).toBe("`tauri`をウェブで検索しました");
  expect(one(step({ type: "other", name: "TodoWrite" }))).toBe("`TodoWrite`");
});

// What Claude Code remembers is of a repository, and in what a Bot did before it had notes.
test.each([
  { is: "メモ", of: note },
  { is: "メモリー", of: memory },
])("says that the $is was updated, however many files that is", ({ is, of }) => {
  const [rule, index] = [of("/m/rule.md", { created: true }), of("/m/index.md")];
  const one = (step: Step, ...all: Step[]) =>
    titleOfOne(step, all)
      .map((part) => ("code" in part ? `\`${part.code}\`` : part.text))
      .join("");
  expect(words(rule)).toBe(`${is}を更新しました`);
  expect(words(rule, index)).toBe(`${is}を更新しました`);
  expect(words(read("/m/index.md"), rule, index)).toBe(`${is}を更新しました`);
  expect(words(rule, edit("/a/a.rs"), run("ls"), index)).toBe(
    `\`a.rs\`を編集し、1件のコマンドを実行し、${is}を更新しました`,
  );
  // Below that line, only several need to be told apart.
  expect(one(rule, edit("/a/a.rs"), rule)).toBe(`${is}を更新しました`);
  expect(one(rule, rule, index)).toBe("`rule.md`を作成しました");
  expect(one(index, rule, index)).toBe("`index.md`を編集しました");
});

test("adds up the lines, the failures and the time", () => {
  const steps = [
    edit("a", { added: 2, removed: 1 }),
    run("b", { outcome: "failed", at: at(60) }),
    run("c", { outcome: "stopped", at: null }),
    edit("a", { added: 3, at: at(30) }),
  ];
  expect(counts(steps)).toEqual({ added: 5, removed: 1, failed: 1 });
  expect(took(steps)).toBe(60_000);
  expect(took([run("a", { at: null })])).toBeNull();
});

test("stays open while others come before and after it", () => {
  const [one, two, three] = [run("a"), run("b"), run("c")];
  const all = [one, two, three];
  const opened = toggled(NOTHING_OPEN, [two, three]);
  expect(isOpen(opened, all)).toBe(true);
  expect(isOpen(toggled(opened, all), all)).toBe(false);

  const output = { type: "text", value: "a" } as const;
  const alone = openedOne(NOTHING_OPEN, two.id, output);
  expect(isOpen(alone, all)).toBe(true);
  expect(alone.alone.get(two.id)).toBe(output);
  const closed = closedOne(alone, all, two.id);
  expect([isOpen(closed, all), closed.alone.size]).toEqual([true, 0]);
  expect(closedOne(alone, [two], two.id)).toEqual(NOTHING_OPEN);
});

test("numbers the lines of a change", () => {
  const lines = [" a", "-b", "+c", "+d", " e", "\\ No newline at end of file"];
  expect(linesOf({ oldStart: 4, newStart: 7, lines })).toEqual([
    { number: 7, sign: " ", text: "a" },
    { number: 5, sign: "-", text: "b" },
    { number: 8, sign: "+", text: "c" },
    { number: 9, sign: "+", text: "d" },
    { number: 10, sign: " ", text: "e" },
  ]);
});
