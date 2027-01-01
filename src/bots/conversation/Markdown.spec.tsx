import { mockIPC } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { Markdown } from "./Markdown";
import { plain } from "./markup";

function html(text: string, unfinished = false): string {
  const { container, unmount } = render(<Markdown text={text} unfinished={unfinished} />);
  const { innerHTML } = container;
  unmount();
  return innerHTML;
}

test("keeps the lines of the text apart only when it is to", () => {
  // As `/config` and `/usage` print them.
  const text = "Usage: a [b ...]\n  c=<value>\n  d=x|y[1m]|z_z\nCost:   $0";
  const lines = (lines: boolean) => {
    const { container, unmount } = render(<Markdown text={text} lines={lines} />);
    const { innerHTML } = container.querySelector("p")!;
    unmount();
    return innerHTML;
  };
  expect(lines(true).split(/<br>\n?/)).toEqual([
    "Usage: a [b ...]",
    "c=&lt;value&gt;",
    "d=x|y[1m]|z_z",
    "Cost:   $0",
  ]);
  expect(lines(false)).not.toContain("<br>");
});

test("reads bold text that Japanese is right beside", () => {
  expect(html("これは**「重要」**です")).toBe("<p>これは<strong>「重要」</strong>です</p>");
});

test("makes links of addresses, which end where Japanese begins", () => {
  const links = (text: string) => [...html(text).matchAll(/href="([^"]*)"/g)].map(([, at]) => at);
  expect(links("https://a.example/xです")).toEqual(["https://a.example/x"]);
  expect(links("（https://a.example/a_(b)）と http://b.example/?q=1。")).toEqual([
    "https://a.example/a_(b)",
    "http://b.example/?q=1",
  ]);
  expect(links("(see https://a.example).")).toEqual(["https://a.example"]);
  expect(links("`https://a.example`")).toEqual([]);
  expect(links("[ここ](https://a.example/b)")).toEqual(["https://a.example/b"]);
});

test("finds the address of a link that is given elsewhere", () => {
  expect(html("[ここ][1]と\n\n```\na\n```\n\n[1]: https://a.example")).toContain(
    '<a href="https://a.example" draggable="false">ここ</a>',
  );
});

test("shows a link that is for no browser as text", () => {
  expect(html("[a.rs](src/a.rs:12)と[b](mailto:b@a.example)")).toBe("<p>a.rsとb</p>");
});

test("runs and fetches nothing that is in the text", () => {
  expect(html("<img src=x onerror=alert(1)>")).not.toContain("<img");
  expect(html("<script>alert(1)</script>")).not.toContain("<script");
  expect(html("[a](javascript:alert(1))")).toBe("<p>a</p>");
  expect(html("![絵](https://a.example/a.png)")).toBe(
    '<p><a href="https://a.example/a.png" draggable="false">絵</a></p>',
  );
});

test("shows tables, struck out text and lists", () => {
  const table = html("| a | b |\n| - | - |\n| 1 | 2 |");
  expect(table).toContain('<div class="table"><table><thead>');
  expect(html("| a |\n| - |\n| 1<br>2 |")).toContain("<td>1<br>\n2</td>");
  expect(html("~~消す~~")).toBe("<p><del>消す</del></p>");
  expect(html("3. 三\n4. 四")).toContain('<ol start="3" style="counter-reset: number 2;">');
  expect(html("- [x] 済み")).toContain('type="checkbox"');
});

test("closes what is still being written", () => {
  expect(html("これは**太", true)).toBe("<p>これは<strong>太</strong></p>");
  expect(html("これは**太")).toBe("<p>これは**太</p>");
  expect(html("```rust\nfn a", true)).toContain("<code>fn a</code>");
});

test("opens a link in the browser and not in the window", () => {
  const opened: unknown[] = [];
  mockIPC((command, args) => {
    opened.push([command, args]);
  });
  render(<Markdown text="[ここ](https://a.example)" />);
  expect(fireEvent.click(screen.getByRole("link"))).toBe(false);
  expect(opened).toEqual([["open_link", { address: "https://a.example" }]]);
});

test("copies all of a code block", async () => {
  const copied: unknown[] = [];
  mockIPC((command, args) => {
    copied.push([command, args]);
    return true;
  });
  render(<Markdown text={"```sh\nls\n\ncat a\n```"} />);
  fireEvent.click(screen.getByRole("button", { name: "コードをコピー" }));
  expect(copied).toEqual([["copy_from_bot", { text: "ls\n\ncat a" }]]);
  expect((await screen.findByText("コピーしました")).role).toBe("status");
});

test("has the plain text of it in one line for VoiceOver", () => {
  expect(plain("## 直した所\n\n1. **隠す**前に`a`\n2. [次](https://a.example)\n")).toBe(
    "直した所 隠す前にa 次",
  );
  expect(plain("```\nls\n```\n終わり")).toBe("ls 終わり");
  expect(plain("直しました。\n\n- 「次」\n- a")).toBe("直しました。「次」a");
  expect(plain("a < b & `<c>` \\*d")).toBe("a < b & <c> *d");
});

test("has all of the text that shows for VoiceOver, and nothing else", () => {
  for (const [text, expected] of [
    ["**Tauri（2.12.1）**に上げました。", "Tauri（2.12.1）に上げました。"],
    ["**直しました。**次は~~これ~~", "直しました。次はこれ"],
    ["| 名前 | 数 |\n| --- | --- |\n| a<br>b | **1** |\n\n終わり", "名前 数 a b 1 終わり"],
    ["Vec<String> を返す", "Vec<String> を返す"],
    ["<details>\na\n</details>\n\n終わり", "<details> a </details> 終わり"],
    ["- [x] 済み\n- 次\n\n---\n\n> 引用\n> 二行目", "済み 次 引用 二行目"],
    [
      "[ここ][1]と https://a.example です\n\n[1]: https://b.example",
      "ここと https://a.example です",
    ],
    ["![絵][1]と ![](https://a.example/b.png)\n\n[1]: a.png", "絵と https://a.example/b.png"],
    // What is beside the columns does not show.
    ["| 名前 |\n| --- |\n| a | b |", "名前 a"],
    ["", ""],
  ]) {
    expect(plain(text)).toBe(expected);
    const { container, unmount } = render(<Markdown text={text} />);
    const shown = container.textContent;
    unmount();
    expect(plain(text).replace(/\s/g, "")).toBe(shown.replace(/\s/g, ""));
  }
});
