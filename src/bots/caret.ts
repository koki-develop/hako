// WebKit draws the caret of a line from the end of the text above it, and as far down as
// what is attached in the line goes: it is as tall as the text in the first line of a block
// alone. No style changes that (https://bugs.webkit.org/show_bug.cgi?id=249621). So what is
// too much of it is covered (caret.css), where no text is, and all else about it stays
// WebKit's own: how it blinks, moves and goes along with what is converted. With the cover
// missing or late, it is only as tall as WebKit makes it.

// A node, and how far into it.
type Place = [Node, number];

// What has no width is the end of a line, after which the letter itself is in the next.
function widest(rects: DOMRectList): DOMRect | undefined {
  return Array.from(rects).reduce<DOMRect | undefined>(
    (most, rect) => (most && most.width >= rect.width ? most : rect),
    undefined,
  );
}

// Where the letter from here is, or what is attached there.
function boxOf(node: Node | null | undefined, at: "first" | "last" | number) {
  if (node instanceof Text) {
    const offset = at === "first" ? 0 : at === "last" ? node.length - 1 : at;
    if (offset < 0 || offset >= node.length) return undefined;
    const range = document.createRange();
    range.setStart(node, offset);
    range.setEnd(node, offset + 1);
    return widest(range.getClientRects());
  }
  return node instanceof HTMLSpanElement ? widest(node.getClientRects()) : undefined;
}

// What is on both sides of a place in the text.
function sidesOf(node: Node, offset: number) {
  if (!(node instanceof Text)) {
    const { childNodes: all } = node;
    return { before: boxOf(all[offset - 1], "last"), after: boxOf(all[offset], "first") };
  }
  return {
    before: offset > 0 ? boxOf(node, offset - 1) : boxOf(node.previousSibling, "last"),
    after: offset < node.length ? boxOf(node, offset) : boxOf(node.nextSibling, "first"),
  };
}

// Covers the caret at this place in the text of `box`. Where a line is folded the page
// cannot tell at which end of the two lines it is, so both are covered.
function cover(box: HTMLElement, [node, offset]: Place): boolean {
  const { before, after } = sidesOf(node, offset);
  const [last, first] = [before ?? after, after ?? before];
  if (!last || !first) return false;
  const { left, top } = box.getBoundingClientRect();
  const { bottom } = box.lastElementChild!.getBoundingClientRect();
  const tall = Math.floor(last.height);
  // In a text WebKit has half of it on each side of its place.
  const half = node instanceof Text ? 1 : 0;
  const put = (name: string, x: number, y: number) => {
    const at = Math.min(Math.max(Math.round(x - left) - half, 0), box.clientWidth - 2);
    const over = Math.floor(y - top);
    box.style.setProperty(`--${name}-x`, `${at + box.scrollLeft}px`);
    box.style.setProperty(`--${name}-y`, `${over + box.scrollTop}px`);
    // Past the end of the text there would be something to scroll to.
    box.style.setProperty(`--${name}-room`, `${Math.floor(bottom - top) - over - tall}px`);
  };
  put("caret-end", before ? last.right : last.left, last.top);
  put("caret-start", after ? first.left : first.right, first.top);
  box.style.setProperty("--caret-text", `${tall}px`);
  return true;
}

// Keeps the caret in the text of `box` as tall as the text. `find` says where it is, if
// there is one. What it returns looks again, for when the text was laid out anew.
export function trimCaret(box: HTMLElement, find: () => Place | null) {
  const look = () => {
    // Where it was may be past the end of the text by now.
    box.removeAttribute("data-caret");
    const place = find();
    if (place && cover(box, place)) box.setAttribute("data-caret", "");
  };
  document.addEventListener("selectionchange", look);
  const observer = new ResizeObserver(look);
  observer.observe(box);
  const stop = () => {
    document.removeEventListener("selectionchange", look);
    observer.disconnect();
  };
  return { look, stop };
}
