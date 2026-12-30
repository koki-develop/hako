import {
  clipOf,
  come,
  type Comes,
  folding,
  go,
  isComing,
  isLong,
  isStill,
  scrolls,
  seen,
  takenUp,
} from "./motion";

// What opens or comes in a long page, and pushes down what is below it as it comes in sight from its
// top. All of the page is where it ends from the start, scrolled as well, and each part of it that is
// in sight goes there from where it was. So the page is laid out once, however much is in it, and
// WebKit moves the parts without the page.

// All that comes and goes in one step of React, which moves the rest together.
type Step = {
  came: Set<HTMLElement>;
  // Where the parts were before, seen from the window.
  tops: Map<Element, number>;
  // How far what scrolls was scrolled.
  scrolled: Map<Element, number>;
};
let step: Step | null = null;

export const slide: Comes = (el, isNew) => {
  if (isNew && !isStill()) {
    const { came, scrolled } = begin();
    came.add(el);
    keepScrolled(el, scrolled);
  }
  return () => {
    if (isStill()) return;
    const { tops, scrolled } = begin();
    keepScrolled(el, scrolled);
    for (const part of around(el)) if (!tops.has(part)) tops.set(part, topOf(part));
    const from = seen(el);
    const { clipPath } = getComputedStyle(el);
    // What did not come in sight yet does not on its way out either.
    const clip = isComing(el) && clipPath.startsWith("inset") ? clipPath : clipOf(0);
    go(el, {
      from,
      // It is back in the page, and takes no room there.
      frames: (el) => {
        el.style.marginBottom = `${folding(el, 1, 0).none}px`;
        return { opacity: [from, 0], clipPath: [clip, clipOf(el.offsetHeight)] };
      },
    });
  };
};

function begin(): Step {
  if (step) return step;
  const now: Step = { came: new Set(), tops: new Map(), scrolled: new Map() };
  step = now;
  // Once React is done, and before what goes is back.
  queueMicrotask(() => {
    step = null;
    move(now);
  });
  return now;
}

function move({ came, tops, scrolled }: Step) {
  const opened = [...came].filter((el) => el.isConnected);
  const from = new Map(opened.map((el) => [el, takenUp(el)]));
  const parts = new Set([...tops.keys(), ...opened.flatMap((el) => [el, ...around(el)])]);
  for (const part of parts) if (!part.isConnected) parts.delete(part);
  const now = new Map([...parts].map((part) => [part, part.getBoundingClientRect()]));
  if (opened.length > 0)
    without(opened, scrolled, () => {
      for (const part of parts) if (!tops.has(part)) tops.set(part, topOf(part));
    });

  const far = (part: Element) => (parts.has(part) ? tops.get(part)! - now.get(part)!.top : 0);
  const moves = [...parts].flatMap((part) => {
    const { top, bottom } = now.get(part)!;
    // What it is in takes it along.
    const by = far(part) - far(part.parentElement!);
    const [first, last] = [Math.min(0, far(part)), Math.max(0, far(part))];
    const isSeen = bottom + last > 0 && top + first < innerHeight;
    return isSeen && Math.abs(by) >= 0.5 ? [{ part: part as HTMLElement, by }] : [];
  });
  const goes = opened.length === 0;
  for (const { part, by } of moves) {
    come(part, { translate: [`0 ${by}px`, "0 0"] }, { goes, isAlong: isComing(part) });
  }
  for (const el of opened) {
    const height = now.get(el)!.height;
    const shown = from.get(el)!;
    // To cut a long text draws it anew each time, so that comes in sight once the rest is out of its
    // way.
    if (isLong(el)) {
      come(el, { opacity: [shown, shown, 1], offset: [0, 0.9, 1] });
      continue;
    }
    // Each by itself: WebKit moves the first without the page.
    come(el, { opacity: [shown, 1] });
    come(el, { clipPath: [clipOf(height * (1 - shown)), clipOf(0)] });
  }
}

/** Looks at the page as it was before these came. */
function without(opened: HTMLElement[], scrolled: Map<Element, number>, look: () => void) {
  const widths = opened.map(({ offsetWidth }) => offsetWidth);
  const tops = [...scrolled.keys()].map((box) => [box, box.scrollTop] as const);
  // As wide as it is, so that a long text in it is not laid out again.
  for (const [at, { style }] of opened.entries()) {
    Object.assign(style, {
      position: "absolute",
      boxSizing: "border-box",
      width: `${widths[at]}px`,
    });
  }
  for (const [box, top] of scrolled) box.scrollTop = top;
  look();
  for (const { style } of opened) Object.assign(style, { position: "", boxSizing: "", width: "" });
  for (const [box, top] of tops) box.scrollTop = top;
}

function keepScrolled(el: HTMLElement, scrolled: Map<Element, number>) {
  let box = el.parentElement;
  while (box && !scrolls(box)) box = box.parentElement;
  if (box && !scrolled.has(box)) scrolled.set(box, box.scrollTop);
}

/**
 * What can move as something comes or goes: what is after it, and after what it is in, up to the
 * page. All of the page can be scrolled for it, so then the rest of it as well.
 */
function around(el: HTMLElement): Element[] {
  const page = el.closest("[data-scrolled]");
  const parts: Element[] = [];
  for (let up: Element = el; up !== page && !scrolls(up) && up !== document.body;) {
    if (up !== el) parts.push(up);
    for (let next = up.nextElementSibling; next; next = next.nextElementSibling) parts.push(next);
    up = up.parentElement!;
  }
  return page ? [...parts, ...page.children] : parts;
}

function topOf(el: Element): number {
  return el.getBoundingClientRect().top;
}
