import { afterEach, expect, test, vi } from "vitest";

import type { Field } from "../backend";
import { begin, contentOf, countOf, isFull, isReady, toggled, wrong } from "./filling";

const base = { key: "a", label: null, description: null, required: true };
const text = (more = {}): Field => ({
  ...base,
  type: "text",
  format: null,
  min: null,
  max: null,
  value: null,
  ...more,
});
const number = (more = {}): Field => ({
  ...base,
  type: "number",
  whole: false,
  min: null,
  max: null,
  value: null,
  ...more,
});
const options = ["r", "g", "b"].map((value) => ({ value, label: value }));
const one = (more = {}): Field => ({ ...base, type: "one", options, value: null, ...more });
const several = (more = {}): Field => ({
  ...base,
  type: "several",
  options,
  min: null,
  max: null,
  value: [],
  ...more,
});

// What goes to the server, or what is wrong.
function given(field: Field, written: string): unknown {
  const filled = { a: [written] };
  const says = wrong(field, [written]);
  expect(isReady([field], filled)).toBe(says === null);
  return says ?? contentOf([field], filled).a;
}

afterEach(() => {
  vi.unstubAllEnvs();
});

test.each<[string, number | string]>([
  ["1.5", 1.5],
  ["-3", -3],
  ["－１．５", -1.5],
  ["−2", -2],
  [" 2 ", 2],
  ["1e3", 1000],
  [".5", 0.5],
  ...[" ", "a", "0x10", "1e400", "1,000", "--1"].map((bad): [string, string] => [
    bad,
    "数値を入力してください",
  ]),
])("takes %j for a number", (written, expected) => {
  expect(given(number(), written)).toBe(expected);
});

test("takes a whole number that it can count to", () => {
  const whole = number({ whole: true });
  expect(given(whole, "1.0")).toBe(1);
  expect(given(whole, "9007199254740991")).toBe(9007199254740991);
  for (const bad of ["1.5", "9007199254740993"]) {
    expect(given(whole, bad)).toBe("整数を入力してください");
  }
});

test("says the ends of what it takes, which count", () => {
  const both = number({ whole: true, min: 1, max: 10 });
  expect([given(both, "1"), given(both, "10")]).toEqual([1, 10]);
  expect(given(both, "11")).toBe("1〜10 の整数を入力してください");
  expect(given(number({ min: 0.5 }), "0")).toBe("0.5 以上の数値を入力してください");
  expect(given(number({ max: 8 }), "9")).toBe("8 以下の数値を入力してください");

  expect(given(text({ min: 3 }), "ab")).toBe("3文字以上で入力してください");
  expect(given(text({ max: 2 }), "abc")).toBe("2文字以内で入力してください");
  const short = text({ min: 2, max: 3 });
  expect(given(short, "abcd")).toBe("2〜3文字で入力してください");
  expect(given(short, "a")).toBe("2〜3文字で入力してください");
  // Each is one character, and two of those that JavaScript counts.
  expect(given(short, "🍣🍣🍣")).toBe("🍣🍣🍣");
});

test("takes the forms that a text can have to have", () => {
  const email = text({ format: "email" });
  expect(given(email, "a@example.com")).toBe("a@example.com");
  expect(given(email, "a@")).toBe("メールアドレスを入力してください");
  const uri = text({ format: "uri" });
  expect(given(uri, "https://example.com/a?b")).toBe("https://example.com/a?b");
  expect(given(uri, "example.com")).toBe("URL を入力してください");
  const date = text({ format: "date" });
  expect(given(date, "2026-1-5")).toBe("2026-01-05");
  for (const bad of ["2026-02-30", "2026/01/05", "2026-13-01", "0001"]) {
    expect(given(date, bad)).toBe("2026-12-31 の形式で入力してください");
  }
});

test("tells the server the time zone of the Mac with a time", () => {
  const time = text({ format: "dateTime" });
  vi.stubEnv("TZ", "Asia/Tokyo");
  expect(given(time, "2026-12-31 9:05")).toBe("2026-12-31T09:05:00+09:00");
  for (const bad of ["2026-12-31", "2026-12-31 24:00", "2026-12-31 18:60"]) {
    expect(given(time, bad)).toBe("2026-12-31 18:00 の形式で入力してください");
  }
  vi.stubEnv("TZ", "America/New_York");
  expect(given(time, "2026-07-01 18:00")).toBe("2026-07-01T18:00:00-04:00");
  // The clocks go forward from 2:00 to 3:00.
  expect(given(time, "2026-03-08 02:30")).toBe("2026-12-31 18:00 の形式で入力してください");
  expect(given(time, "2026-11-01 01:30")).toBe("2026-11-01T01:30:00-04:00");
});

test("begins with what the server has there, also when it does not go", () => {
  vi.stubEnv("TZ", "Asia/Tokyo");
  const time = text({ format: "dateTime", value: "2026-12-26T00:30:20Z" });
  expect(begin([time])).toEqual({ a: ["2026-12-26 09:30"] });
  expect(begin([text({ format: "dateTime", value: "soon" })])).toEqual({ a: ["soon"] });
  expect(begin([{ ...base, type: "yesNo", value: false }])).toEqual({ a: ["false"] });
  expect(begin([number({ value: 1.5 })])).toEqual({ a: ["1.5"] });
  expect(begin([several({ value: ["r"] })])).toEqual({ a: ["r"] });
  expect(begin([one()])).toEqual({ a: [] });
});

test("sends each value as what it is, and nothing for what is empty", () => {
  const fields: Field[] = [
    { ...number({ whole: true }), key: "n" },
    { ...base, type: "yesNo", value: null, key: "y" },
    { ...several(), key: "s" },
    { ...several({ required: false, min: 1 }), key: "t" },
    { ...text({ required: false }), key: "u" },
    { ...one(), key: "o" },
  ];
  const filled = { n: ["5"], y: ["false"], s: [], t: [], u: [], o: ["g"] };
  expect(isReady(fields, filled)).toBe(true);
  // An empty list is an answer to what has to be answered.
  expect(contentOf(fields, filled)).toEqual({ n: 5, y: false, s: [], o: "g" });
  expect(isReady(fields, { ...filled, o: [] })).toBe(false);
  expect(isReady(fields, { ...filled, n: [] })).toBe(false);
});

test("counts how many are chosen", () => {
  const two = several({ min: 2, max: 2 });
  expect(isReady([two], { a: ["r"] })).toBe(false);
  expect(isReady([several({ min: 1 })], { a: [] })).toBe(false);
  expect(isFull(two, ["r", "g"])).toBe(true);
  const count = (min: number | null, max: number | null) => countOf(several({ min, max }));
  expect([count(2, 3), count(2, null), count(null, 2), count(1, null), count(2, 2)]).toEqual([
    "2〜3つ",
    "2つ以上",
    "2つまで",
    null,
    "2つ",
  ]);
});

test("takes back only what does not have to be answered", () => {
  expect(toggled(one(), ["r"], "r")).toEqual(["r"]);
  expect(toggled(one({ required: false }), ["r"], "r")).toEqual([]);
  expect(toggled(one(), ["r"], "g")).toEqual(["g"]);
  // In the order that they are shown in.
  expect(toggled(several(), ["b"], "r")).toEqual(["r", "b"]);
  expect(toggled(several(), ["r", "b"], "r")).toEqual(["b"]);
});

test("takes an option that is an empty text for a choice", () => {
  const options = ["", "x"].map((value) => ({ value, label: value || "なし" }));
  expect(isReady([one({ options })], { a: [""] })).toBe(true);
  expect(contentOf([one({ options, required: false })], { a: [""] })).toEqual({ a: "" });
  expect(contentOf([several({ options })], { a: ["", "x"] })).toEqual({ a: ["", "x"] });
  expect(begin([one({ options, value: "" })])).toEqual({ a: [""] });
  expect(begin([text({ value: "" })])).toEqual({ a: [] });
});

test("wants the length also of what has a format", () => {
  const field = text({ format: "email", max: 9 });
  expect(given(field, "a@b.co")).toBe("a@b.co");
  expect(given(field, "abc@example.com")).toBe("9文字以内で入力してください");
});

test("sends an address as any server can read it", () => {
  const field = text({ format: "uri" });
  expect(given(field, "https://a.com?b=c|d")).toBe("https://a.com?b=c|d");
  expect(given(field, "https://例え.jp/あ b")).toBe("https://xn--r8jz45g.jp/%E3%81%82%20b");
});
