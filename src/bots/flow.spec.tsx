import { render } from "@testing-library/react";
import { expect, test } from "vitest";

import { further, type Flow, NOWHERE, placeOf } from "./flow";
import { Markdown } from "./Markdown";

const ANSWERS = [
  `原因は、\`tray.rs\` が**起動の直後に**アイコンを読むことでした。

1. \`bun install\` を実行する（「一度だけ」でよい）。
2. [説明](https://a.example/b_(c)) を読む

| コマンド | 内容 |
| --- | --- |
| \`cargo test\` | Rust の\`テスト\`、全部 |
| \`a \\| b\` | x |

- **太字**: *斜体* と ~~取り消し~~
  - snake_case と don't、「引用」。
- [x] 済み

> 引用の中の **太字** と \`code\`、⚠️ 1️⃣ café 👨‍👩‍👧 です。`,
  `~~~swift
let a = b -> c

func to(_ x: Int) { "日本語" }
~~~

- 手順:

  \`\`\`sh
  echo "\`x\`" # | y |
  \`\`\``,
  `## 見出し

---

|x| は絶対値、2 ** 3 は 8、配列[0] と配列[1](仮) です。それは https://a.example/x_y?z=1 と
a | b です。1998 年。
Typed values are checked, too. 次は [確認済みの項目] で、配列 [1, 2, 3] と区間 [0, 10) です。
- [修正] \`*\` と \`c\`**\`d\`**、[説明](https://a.example) と ⌘K と A→B、x≥3、25℃、￥500、数は３０％、3~5 と 7~9 です

終わり`,
];

// Each letter that shows, with all it is in.
function lettersOf(text: string, unfinished: boolean): string[] {
  const { container, unmount } = render(<Markdown text={text} unfinished={unfinished} />);
  const letters: string[] = [];
  const read = (node: Node, within: string) => {
    if (node instanceof Element && node.matches(".copy, .heard")) return;
    if (node instanceof Element && node.matches("hr, input"))
      letters.push(`${within}/${node.tagName}`);
    if (node.nodeType === Node.TEXT_NODE) {
      for (const letter of node.textContent!.replace(/\s/g, ""))
        letters.push(`${within} ${letter}`);
    }
    // A paragraph in a list looks as its text does without one.
    // oxlint-disable-next-line unicorn/prefer-spread
    node.childNodes.forEach((child) =>
      read(child, `${within}/${child.nodeName}`.replace(/LI\/P$/, "LI")),
    );
  };
  read(container, "");
  unmount();
  return letters;
}

test.each(ANSWERS)("shows nothing that looks different once more arrives (%#)", (answer) => {
  const all = lettersOf(answer, false);
  const ends = new Set<number>();
  for (let to = 1; to < answer.length; to++) {
    const { end } = placeOf(answer.slice(0, to), to);
    if (ends.has(end)) continue;
    ends.add(end);
    const letters = lettersOf(answer.slice(0, end), true);
    expect(letters).toEqual(all.slice(0, letters.length));
  }
});

const SENTENCES: [string, string][] = [
  ["2 ** 3 は 8、その", "2 ** 3 は 8、そ"],
  ["|x| は絶対値で、", "|x| は絶対値"],
  ["配列[0] を見る", "配列[0] を見"],
  ["配列[0](仮の値) を見る", "配列[0](仮の値) を見"],
  ["1998 年の話", "1998 年の"],
  [`https://a.example/${"x".repeat(70)}`, `https://a.example/${"x".repeat(70)}`],
  // The end of a line may come before what follows.
  ["これは「引用", "これは「引"],
  [`区間は [0, 10) で、${"あ".repeat(70)}`, `区間は [0, 10) で、${"あ".repeat(69)}`],
  [
    `[a](https://a.example/${"x".repeat(2000)}) です`,
    `[a](https://a.example/${"x".repeat(2000)}) で`,
  ],
  ["値は `true", "値は "],
  ["値は true ", "値は true "],
  // A line can break at none of these.
  ["押すのは ⌘K", "押すのは "],
  ["これは A→B", "これは "],
  ["気温は 25℃", "気温は "],
  ["割合は３０％", "割合は３"],
];

test("waits for no more than it has to", () => {
  for (const [arrived, placed] of SENTENCES) {
    const { end } = placeOf(arrived, arrived.length);
    expect(arrived.slice(0, end)).toBe(placed);
  }
});

const GAPS = [16, 40, 120, 250, 430];

// Goes on for as long as it arrives, `size` letters after each gap, and says when there was
// something new.
function flowed(text: string, gap: number, size: number): { times: number[]; flow: Flow } {
  let flow = NOWHERE;
  let arrived = "";
  const times: number[] = [];
  for (let now = 0; arrived.length < text.length; now += 1000 / 60) {
    arrived = text.slice(0, size * (1 + Math.floor(now / gap)));
    const next = further(flow, arrived, 1000 / 60);
    expect(next.at).toBeGreaterThanOrEqual(flow.at);
    expect(next.at).toBeLessThanOrEqual(arrived.length);
    expect(next.end).toBeGreaterThanOrEqual(flow.end);
    if (Math.floor(next.at) > Math.floor(flow.at)) times.push(now);
    flow = next;
  }
  return { times, flow };
}

test("goes on evenly, however far apart the pieces are", () => {
  const text = "日本語の文章がずっと続いていく".repeat(60);
  for (const gap of GAPS) {
    const { times } = flowed(text, gap, Math.max(1, Math.round(gap / 10)));
    // Not at the beginning, where nothing has gathered yet.
    const waits = times.slice(1).map((time, at) => time - times[at]);
    expect(Math.max(...waits.slice(Math.round(waits.length / 4)))).toBeLessThan(60);
  }
});

test("does not fall further behind what arrives", () => {
  const text = "日本語の文章がずっと続いていく".repeat(60);
  for (const gap of GAPS) {
    const { flow } = flowed(text, gap, Math.max(1, Math.round(gap / 10)));
    expect(text.length - flow.at).toBeLessThan(110);
  }
});
