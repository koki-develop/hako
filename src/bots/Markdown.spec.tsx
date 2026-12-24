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

test("runs and fetches nothing that is in the text", () => {
  expect(html("<img src=x onerror=alert(1)>")).not.toContain("<img");
  expect(html("<script>alert(1)</script>")).not.toContain("<script");
  expect(html("[a](javascript:alert(1))")).toContain('href=""');
  expect(html("![絵](https://a.example/a.png)")).toBe(
    '<p><a href="https://a.example/a.png" draggable="false">絵</a></p>',
  );
});

test("shows tables, struck out text and lists", () => {
  const table = html("| a | b |\n| - | - |\n| 1 | 2 |");
  expect(table).toContain('<div class="table"><table><thead>');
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

test("copies all of a code block", () => {
  let copied = "";
  // jsdom has no clipboard: this is what WebKit does.
  document.execCommand = () => {
    const event = new Event("copy", { cancelable: true, bubbles: true });
    const clipboardData = { setData: (_: string, text: string) => (copied = text) };
    document.body.dispatchEvent(Object.assign(event, { clipboardData }));
    return true;
  };
  render(<Markdown text={"```sh\nls\n\ncat a\n```"} />);
  fireEvent.click(screen.getByRole("button", { name: "コードをコピー" }));
  expect(copied).toBe("ls\n\ncat a");
  expect(screen.getByRole("status").textContent).toBe("コピーしました");
});

test("has the plain text of it in one line for the list", () => {
  expect(plain("## 直した所\n\n1. **隠す**前に`a`\n2. [次](https://a.example)\n")).toBe(
    "直した所 隠す前にa 次",
  );
  expect(plain("```\nls\n```\n終わり")).toBe("ls 終わり");
  expect(plain("a < b & `<c>` \\*d")).toBe("a < b & <c> *d");
});
