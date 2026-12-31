// WebKit draws the caret of a line from the end of the text above it, and as far down as
// what is attached in the line goes: it is as tall as the text in the first line of a block
// alone. No style changes that (https://bugs.webkit.org/show_bug.cgi?id=249621). So what is
// too much of it is covered (caret.css), where no text is, and all else about it stays
// WebKit's own: how it blinks, moves and goes along with what is converted. With the cover
// missing or late, it is only as tall as WebKit makes it.

// A node, and how far into it.
type Place = [Node, number];

const letters = new Intl.Segmenter();

// The lines that a part of a text is in.
function linesOf(node: Text, from: number, to: number): DOMRect[] {
  const range = document.createRange();
  range.setStart(node, from);
  range.setEnd(node, to);
  return Array.from(range.getClientRects());
}

// Where the letter before this place in a text is. WebKit rounds where a letter ends, but
// not where a text does.
function letterBefore(node: Text, to: number): DOMRect | undefined {
  const near = node.data.slice(Math.max(0, to - 32), to);
  const from = to - (Array.from(letters.segment(near)).pop()?.segment.length ?? 0);
  if (to === from) return undefined;
  const last = linesOf(node, from, to).pop();
  if (!last || to < node.length) return last;
  const { right } = linesOf(node, 0, to).pop()!;
  return new DOMRect(last.left, last.top, right - last.left, last.height);
}

// The first letter of a folded line is at the end of the line above it too, with no width.
function letterAfter(node: Text, from: number): DOMRect | undefined {
  const [near] = letters.segment(node.data.slice(from, from + 32));
  return near && linesOf(node, from, from + near.segment.length).pop();
}

// The text or what is attached next to a place, past what ProseMirror puts around that.
function besides(node: Node | null | undefined, on: "previousSibling" | "nextSibling") {
  let next = node;
  while (next && !(next instanceof Text || next instanceof HTMLSpanElement)) next = next[on];
  return next;
}

// What is on both sides of a place in the text.
function sidesOf(node: Node, offset: number) {
  if (node instanceof Text && offset > 0 && offset < node.length) {
    return { before: letterBefore(node, offset), after: letterAfter(node, offset), inText: true };
  }
  const isText = node instanceof Text;
  const [before, after] = isText
    ? offset > 0
      ? [node, besides(node.nextSibling, "nextSibling")]
      : [besides(node.previousSibling, "previousSibling"), node]
    : [
        besides(node.childNodes[offset - 1], "previousSibling"),
        besides(node.childNodes[offset], "nextSibling"),
      ];
  return {
    before: before instanceof Text ? letterBefore(before, before.length) : boxOf(before),
    after: after instanceof Text ? letterAfter(after, 0) : boxOf(after),
    inText: before instanceof Text || after instanceof Text,
  };
}

function boxOf(attached: HTMLSpanElement | null | undefined): DOMRect | undefined {
  return attached?.getClientRects()[0];
}

// Covers the caret at this place in the text of `box`. Where a line is folded the page
// cannot tell at which end of the two lines it is, so both are covered.
function cover(box: HTMLElement, [node, offset]: Place): boolean {
  const { before, after, inText } = sidesOf(node, offset);
  const [last, first] = [before ?? after, after ?? before];
  if (!last || !first) return false;
  const { left, top } = box.getBoundingClientRect();
  const { bottom } = box.lastElementChild!.getBoundingClientRect();
  const tall = Math.floor(last.height);
  const at = (x: number, y: number) => {
    // By a text half of the caret is on each side of its place. By what is attached alone
    // all of it is after that. A space can be past the right end, where it never goes.
    const from = Math.round(x - left) - (inText ? 1 : 0);
    const across = Math.min(Math.max(from, 0), box.clientWidth - 1);
    const down = Math.floor(y - top);
    return {
      x: across + box.scrollLeft,
      y: down + box.scrollTop,
      // What there is of the box to the right and below: past it there would be something to
      // scroll to.
      wide: box.clientWidth - across,
      room: Math.floor(bottom - top) - down - tall,
    };
  };
  const end = at(before ? last.right : last.left, last.top);
  const start = at(after ? first.left : first.right, first.top);
  const sizes = {
    "--caret-text": tall,
    "--caret-end-x": end.x,
    "--caret-end-y": end.y,
    "--caret-end-wide": end.wide,
    "--caret-end-room": end.room,
    "--caret-start-x": start.x,
    "--caret-start-y": start.y,
    "--caret-start-wide": start.wide,
    "--caret-start-room": start.room,
  };
  for (const [name, size] of Object.entries(sizes)) box.style.setProperty(name, `${size}px`);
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
  box.addEventListener("focusin", look);
  const observer = new ResizeObserver(look);
  observer.observe(box);
  const stop = () => {
    document.removeEventListener("selectionchange", look);
    box.removeEventListener("focusin", look);
    observer.disconnect();
  };
  return { look, stop };
}
