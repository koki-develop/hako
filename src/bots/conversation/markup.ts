// How the page reads Markdown, and what it does with it besides drawing it.

import type { Element, ElementContent, Root as Html, RootContent } from "hast";
import { marked } from "marked";
import type { Link, Nodes, PhrasingContent, Root } from "mdast";
import { gfmStrikethroughFromMarkdown } from "mdast-util-gfm-strikethrough";
import { gfmTableFromMarkdown } from "mdast-util-gfm-table";
import { gfmTaskListItemFromMarkdown } from "mdast-util-gfm-task-list-item";
import { gfmStrikethrough } from "micromark-extension-gfm-strikethrough";
import { gfmTable } from "micromark-extension-gfm-table";
import { gfmTaskListItem } from "micromark-extension-gfm-task-list-item";
import remarkCjkFriendly from "remark-cjk-friendly/parseOnly";
import remarkParse from "remark-parse";
import remarkRehype from "remark-rehype";
import remend from "remend";
import { type PluggableList, unified } from "unified";

// The parts that are drawn on their own, so that only the last one is drawn again while
// Claude writes. With `unfinished`, what is not closed yet at its end is taken as closed.
export function blocksOf(text: string, unfinished: boolean): string[] {
  // A link comes whole (`placeOf`), so that a bracket without its end is one.
  const whole = unfinished ? remend(text, { katex: false, links: false, images: false }) : text;
  const tokens = marked.lexer(whole);
  // What the links are for that name it elsewhere: [so][1].
  const named = tokens.filter(({ type }) => type === "def").map(({ raw }) => raw);
  return tokens.map(({ type, raw }) =>
    named.length === 0 || type === "def" || type === "code" ? raw : [raw, ...named].join("\n\n"),
  );
}

// How the page reads Markdown, to draw it and to have it read out.
export const reading: PluggableList = [remarkGithub, remarkCjkFriendly, remarkText];
// `react-markdown` goes on like this, and shows HTML as it is written.
const drawn = unified()
  .use(remarkParse)
  .use(reading)
  .use(remarkRehype, { allowDangerousHtml: true });

// The text that shows, in one line.
export function plain(text: string): string {
  const blocks = blocksOf(text, false).map((block) => shown(drawn.runSync(drawn.parse(block))));
  // Each block is on a line of its own, and so is a cell of a table. These leave room after
  // them already.
  const lines = blocks.join("\n").replace(/([。、！？」）])\s*\n\s*/g, "$1");
  return lines.replace(/\s+/g, " ").trim();
}

function shown(node: Html | RootContent): string {
  if ("value" in node) return node.value;
  if (node.type === "element" && node.tagName === "br") return "\n";
  // As `Markdown` has it.
  if (node.type === "element" && node.tagName === "img") {
    return String(node.properties.alt || node.properties.src);
  }
  return "children" in node ? node.children.map(shown).join("") : "";
}

// Tables, struck out text and lists of tasks. One tilde is none, as in 3~5. `remark-gfm` has them too, but its links
// are found with a lookbehind, which stops the whole page before macOS 13.3.
function remarkGithub(this: { data: () => object }) {
  const data: { micromarkExtensions?: unknown[]; fromMarkdownExtensions?: unknown[] } = this.data();
  (data.micromarkExtensions ??= []).push(
    gfmTable(),
    gfmStrikethrough({ singleTilde: false }),
    gfmTaskListItem(),
  );
  (data.fromMarkdownExtensions ??= []).push(
    gfmTableFromMarkdown(),
    gfmStrikethroughFromMarkdown(),
    gfmTaskListItemFromMarkdown(),
  );
}

// Makes links of the addresses in the text, and new lines of `<br>`, the one way to have
// one in a table. An address ends before the first letter that is not ASCII, as Japanese
// goes on without a space after it.
function remarkText() {
  return (tree: Root) => within(tree);
}

// Has each line of the text on a line of its own.
export function remarkLines() {
  return (tree: Root) => apart(tree);
}

// Puts each run of text in an element that `Ink` can fade. Code is in one already.
export function rehypeRuns() {
  return (tree: Html) => inRuns(tree);
}

// White space in them is only between their elements.
const HOLDS = new Set(["table", "thead", "tbody", "tr", "ul", "ol", "li", "blockquote"]);

function inRuns(node: Html | Element) {
  if (node.type === "element" && node.tagName === "code") {
    node.properties.dataRun = "";
    return;
  }
  const holds = node.type === "root" || HOLDS.has(node.tagName);
  const children = (node.children as RootContent[]).map((child) => {
    if (child.type === "element") inRuns(child);
    if (child.type !== "text" || (holds && child.value.trim() === "")) return child;
    const run: Element = {
      type: "element",
      tagName: "span",
      properties: { dataRun: "" },
      children: [child],
    };
    return run;
  });
  node.children = children as ElementContent[];
}

function apart(node: Nodes) {
  if (!("children" in node)) return;
  const children = (node.children as Nodes[]).flatMap((child): Nodes[] => {
    if (child.type !== "text") return [child];
    const lines = child.value.split("\n");
    return lines.flatMap((value, at): Nodes[] => {
      const line: Nodes = { type: "text", value };
      return at === 0 ? [line] : [{ type: "break" }, line];
    });
  });
  children.forEach(apart);
  (node as { children: Nodes[] }).children = children;
}

function within(node: Nodes) {
  if (!("children" in node) || node.type === "link" || node.type === "linkReference") return;
  const children = (node.children as Nodes[]).flatMap((child): Nodes[] => {
    if (child.type === "text") return linked(child.value);
    if (child.type === "html" && /^<br\s*\/?>$/i.test(child.value)) return [{ type: "break" }];
    return [child];
  });
  children.forEach(within);
  (node as { children: Nodes[] }).children = children;
}

function linked(text: string): PhrasingContent[] {
  const parts: PhrasingContent[] = [];
  let from = 0;
  for (const found of text.matchAll(/\bhttps?:\/\/[!-~]+/g)) {
    const address = trimmed(found[0]);
    if (found.index > from) parts.push({ type: "text", value: text.slice(from, found.index) });
    const link: Link = {
      type: "link",
      url: address,
      children: [{ type: "text", value: address }],
    };
    parts.push(link);
    from = found.index + address.length;
  }
  if (from < text.length) parts.push({ type: "text", value: text.slice(from) });
  return parts;
}

// Without what is after the address and not of it: the end of a sentence, or the bracket
// that was opened before it.
function trimmed(address: string): string {
  for (;;) {
    const last = address[address.length - 1];
    const closes = last === ")" && count(address, ")") > count(address, "(");
    if (!closes && !/[.,:;!?'"*_~\]}>]/.test(last)) return address;
    address = address.slice(0, -1);
  }
}

function count(text: string, letter: string): number {
  return text.split(letter).length - 1;
}
