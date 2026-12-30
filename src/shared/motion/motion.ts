// How what comes and goes in a page moves. What moves and what does not is in DESIGN-REASONS.md, and
// how long it takes and its curve are in values.css.
//
// What something is changes at once, and only how it looks catches up. So React takes out at once
// what closed, and that is put back in its place for a moment, where nothing can be done with it, to
// go out of sight there. Whatever the user presses next is not for it.
//
// Each of the functions below begins to move an element that came into the page, and gives what is to
// be called right before React takes it out: the two halves of an effect, or of a ref.

type Leave = () => void;
// `isNew` is false for what was there as what it is in came, as the rows of a list that opens.
export type Comes = (el: HTMLElement, isNew: boolean) => Leave;

// How far what comes moves, in pixels: the step between two parts of one group (DESIGN-REASONS.md,
// "Room"). It is less than a line, so that what is read stays in its place.
const FAR = 8;
// How far a shadow or a ring goes out of what has it, to the sides. Those above and below are cut.
const AROUND = 40;
// How many letters in something take too long to lay out once more, only to see it go.
const LONG = 10_000;

// What goes out of sight, and how to end that.
const going = new Map<HTMLElement, () => void>();
// What comes in sight, or changes its height.
const coming = new Map<HTMLElement, { run: Animation; to: number | undefined }>();
// While nothing that closes is to be seen, as while a window hides.
let isAtOnce = false;
// Who waits for all of it to be over.
let waiting: (() => void)[] = [];
// Where the user pressed last.
let pressed = { x: 0, y: 0 };

document.addEventListener(
  "pointerdown",
  ({ clientX: x, clientY: y }) => {
    pressed = { x, y };
  },
  true,
);
// A page that is out of sight draws nothing, so what goes would still be there as it shows again.
document.addEventListener("visibilitychange", () => {
  if (document.hidden) settle();
});

function isStill(): boolean {
  return matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function timing(name: "--comes" | "--goes"): KeyframeAnimationOptions {
  const style = getComputedStyle(document.documentElement);
  return {
    duration: Number.parseFloat(style.getPropertyValue(name)),
    easing: style.getPropertyValue("--curve").trim(),
  };
}

/** Ends at once all that goes, and what changes its height. */
export function settle() {
  for (const end of going.values()) end();
  for (const { run } of coming.values()) run.finish();
}

/** Does something that takes parts out of the page, and none of them is seen going. */
export function atOnce(act: () => void) {
  settle();
  isAtOnce = true;
  try {
    act();
  } finally {
    isAtOnce = false;
  }
}

/** Whether something that went is still in sight, or something changes its height. */
export function isMoving(): boolean {
  return going.size > 0 || coming.size > 0;
}

/** Once nothing moves any more. */
export function whenStill(): Promise<void> {
  return isMoving() ? new Promise((resolve) => waiting.push(resolve)) : Promise.resolve();
}

/** Where an element ends in the window, or will once it does not move, whichever is further down. */
export function bottomOf(el: HTMLElement): number {
  const { bottom } = el.getBoundingClientRect();
  const to = coming.get(el)?.to;
  if (to === undefined) return bottom;
  const top = el.offsetParent!.getBoundingClientRect().top + el.offsetTop;
  return Math.max(bottom, top + to);
}

function over() {
  if (isMoving()) return;
  const told = waiting;
  waiting = [];
  for (const tell of told) tell();
}

function come(el: HTMLElement, frames: PropertyIndexedKeyframes, to?: number) {
  const run = el.animate(frames, timing("--comes"));
  coming.set(el, { run, to });
  const end = () => {
    if (coming.get(el)?.run !== run) return;
    coming.delete(el);
    over();
  };
  run.finished.then(end, end);
}

/** How much of it is in sight, from 0 to 1. */
function seen(el: HTMLElement): number {
  return Number.parseFloat(getComputedStyle(el).opacity);
}

type Going = {
  // How much of it was in sight, when that is known already.
  from?: number;
  // Where it is put back, when that is not where it was.
  into?: HTMLElement;
  // What it needs to look there as it did.
  place?: Partial<CSSStyleDeclaration>;
  // Whether something else took its place.
  isReplaced?: () => boolean;
  frames: (el: HTMLElement, from: number) => PropertyIndexedKeyframes;
};

/**
 * Puts what React is about to take out back in its place once it has, and has it go out of sight.
 * It is the element itself, as a copy would load its pictures again, or its frame alone where a long
 * text is in it.
 */
function go(out: HTMLElement, { into, place, isReplaced, frames, ...was }: Going) {
  if (isAtOnce || isStill()) return;
  const [parent, next] = [into ?? out.parentElement!, into ? null : out.nextSibling];
  const from = was.from ?? seen(out);
  const el = out.textContent.length > LONG ? frameOf(out) : out;
  const scrolled = scrollsOf(out);
  queueMicrotask(() => {
    // It went with all that is around it, or did not go: in development, React ends each effect
    // once to try it.
    if (!parent.isConnected || out.isConnected || isReplaced?.()) return;
    // It is no part of the page any more, by its name either.
    for (const name of ["id", "role", "aria-live", "aria-modal"]) el.removeAttribute(name);
    el.inert = true;
    el.setAttribute("aria-hidden", "true");
    el.dataset.gone = "";
    Object.assign(el.style, place);
    parent.insertBefore(el, next?.parentNode === parent ? next : null);
    for (const [box, top] of scrolled) box.scrollTop = top;

    const run = el.animate(frames(el, from), { ...timing("--goes"), fill: "forwards" });
    const end = () => {
      if (going.get(el) !== end) return;
      going.delete(el);
      el.remove();
      run.cancel();
      over();
    };
    going.set(el, end);
    run.finished.then(end, end);
  });
}

/** What is around something, as large, with nothing in it. */
function frameOf(el: HTMLElement): HTMLElement {
  const frame = el.cloneNode(false) as HTMLElement;
  frame.style.boxSizing = "border-box";
  frame.style.height = `${el.offsetHeight}px`;
  return frame;
}

/** What is scrolled in it and around it, which taking it out undoes. */
function scrollsOf(el: HTMLElement): [Element, number][] {
  const boxes: Element[] = [el, ...el.querySelectorAll("[tabindex]")];
  for (let up = el.parentElement; up; up = up.parentElement) boxes.push(up);
  return boxes.filter(({ scrollTop }) => scrollTop > 0).map((box) => [box, box.scrollTop]);
}

const fades = (_: HTMLElement, from: number) => ({ opacity: [from, 0] });

/* Over the page. Each of these is there because the user opened it, so all of it is new. */

type Point = { x: number; y: number };

/** Gets a little larger from a point, as it opened from there. */
function grow(el: HTMLElement, { x, y }: Point) {
  const { offsetWidth: width, offsetHeight: height } = el;
  el.style.transformOrigin = `${x}px ${y}px`;
  const small = 1 - FAR / Math.max(width, height);
  come(el, { opacity: [0, 1], scale: [small, 1] }, height);
}

/** What stays where it was, whatever becomes of what is around it. */
function placeOf(el: HTMLElement): Partial<CSSStyleDeclaration> {
  if (getComputedStyle(el).position !== "absolute") return {};
  const { offsetTop, offsetLeft, offsetWidth, offsetHeight } = el;
  return {
    top: `${offsetTop}px`,
    left: `${offsetLeft}px`,
    right: "auto",
    bottom: "auto",
    boxSizing: "border-box",
    width: `${offsetWidth}px`,
    height: `${offsetHeight}px`,
    maxHeight: "none",
    boxShadow: getComputedStyle(el).boxShadow,
  };
}

/** A menu that opened where the user pressed, or by the button `from` when a key opened it. */
export function menu(el: HTMLElement, from?: Element | null): Leave {
  if (!isStill()) {
    const box = el.getBoundingClientRect();
    const by = from?.getBoundingClientRect();
    const { x, y } = by ? { x: by.left + by.width / 2, y: by.top + by.height / 2 } : pressed;
    const within = (at: number, most: number) => Math.min(Math.max(at, 0), most);
    grow(el, { x: within(x - box.left, box.width), y: within(y - box.top, box.height) });
  }
  return () => go(el, { place: placeOf(el), frames: fades });
}

/** What shows above the part that it is about. */
export const above: Comes = (el, isNew) => {
  if (isNew && !isStill()) grow(el, { x: 0, y: el.offsetHeight });
  return () => go(el, { place: placeOf(el), frames: fades });
};

const BELOW = '[data-actions="below"] > *';
// The list of actions that React took out, until it is known whether another takes its place.
let taken: { parent: Element; height: number } | null = null;

/**
 * The list of actions of the launcher, from the corner that is next to the button for it, with a key
 * as well. What takes its place in the same moment is the same frame with something else in it, so
 * that only its height changes.
 */
export function actions(el: HTMLElement): Leave {
  const [was, height] = [taken, el.offsetHeight];
  const isInPlace = was !== null && was.parent === el.parentElement;
  if (isInPlace) taken = null;
  if (!isStill()) {
    if (isInPlace) {
      come(
        el,
        { height: [`${was.height}px`, `${height}px`], overflow: ["hidden", "hidden"] },
        height,
      );
      for (const child of el.children) child.animate({ opacity: [0, 1] }, timing("--comes"));
    } else grow(el, { x: el.offsetWidth, y: el.matches(BELOW) ? 0 : height });
  }
  return () => {
    const mine = { parent: el.parentElement!, height: el.offsetHeight };
    taken = mine;
    // Where it is by then, the window keeps its room for it (launcher/windowSize.ts).
    const isBelow = el.matches(BELOW);
    const isReplaced = () => taken !== mine;
    go(el, { place: placeOf(el), isReplaced, frames: fades });
    if (isBelow) el.dataset.below = "";
    queueMicrotask(() => {
      if (!isReplaced()) taken = null;
    });
  };
}

/** What covers the window and asks or shows something: the page gets dark, and the box in it opens. */
export function cover(el: HTMLElement): Leave {
  if (!isStill()) {
    come(el, { opacity: [0, 1] });
    const box = el.firstElementChild as HTMLElement;
    // A little to each side, as it opens from its middle.
    box.animate({ scale: [1 - FAR / box.offsetWidth, 1] }, timing("--comes"));
  }
  // At the end of the page, as nothing is over it there.
  return () => go(el, { into: document.body, frames: fades });
}

/* In the page, with something below that it pushes down */

/**
 * What opens or comes in a page, and pushes down what is below it as it comes in sight from its top.
 * It is as high as it will be from the start, and what is below lies on it. So what is in it is laid
 * out once, and is not squeezed.
 */
export const fold: Comes = (el, isNew) => {
  // Once all that comes with it is there and went where it is to be.
  if (isNew && !isStill()) queueMicrotask(() => el.isConnected && unfold(el));
  return () => {
    const from = seen(el);
    coming.get(el)?.run.cancel();
    go(el, { from, frames: (el, from) => folding(el, from, 0).frames });
  };
};

function unfold(el: HTMLElement) {
  // It opens again while it still closes, and goes on from there.
  const was = [el.previousElementSibling, el.nextElementSibling].find(
    (near) => near instanceof HTMLElement && going.has(near) && near.className === el.className,
  ) as HTMLElement | undefined;
  const from = was ? seen(was) : 0;
  if (was) going.get(was)!();
  const { frames, room } = folding(el, from, 1);
  // A page that scrolls is as long as it will be from the start too, so that it can go right away
  // to where it is to show (`scrollTo`).
  const page = el.closest("[data-scrolled]");
  page?.animate(
    // react-doctor-disable-next-line react-doctor/no-layout-property-animation
    { paddingBottom: [`${room * (1 - from)}px`, "0px"] },
    { ...timing("--comes"), composite: "add" },
  );
  come(el, frames);
}

/** How it goes from a part of it in sight to another, and how much room it takes. */
function folding(el: HTMLElement, from: number, to: number) {
  const below = belowOf(el);
  const own = Number.parseFloat(getComputedStyle(el).marginBottom);
  const { offsetHeight: height, offsetWidth: width } = el;
  const whole = below.at();
  // Out of the way and as wide as it is, so that a long text in it is not laid out again.
  Object.assign(el.style, { position: "absolute", boxSizing: "border-box", width: `${width}px` });
  const without = below.at();
  Object.assign(el.style, { position: "", boxSizing: "", width: "" });
  const room = whole - without;
  // Margins that meet are one, so the first try can be off by one of them.
  el.style.marginBottom = `${own - room}px`;
  const none = own - room - (below.at() - without);
  el.style.marginBottom = "";
  below.end();
  const at = (part: number) => ({
    margin: `${none + (own - none) * part}px`,
    clip: `inset(-4px ${-AROUND}px ${height * (1 - part)}px ${-AROUND}px)`,
  });
  const [first, last] = [at(from), at(to)];
  return {
    room,
    frames: {
      opacity: [from, to],
      marginBottom: [first.margin, last.margin],
      clipPath: [first.clip, last.clip],
    },
  };
}

/** Where what is below an element begins, seen from what it is in. */
function belowOf(el: HTMLElement) {
  const parent = el.parentElement!;
  let next: Element | null = null;
  for (let up: Element = el; !next && !scrolls(up) && up !== document.body;) {
    next = up.nextElementSibling;
    while (next && !isInFlow(next)) next = next.nextElementSibling;
    up = up.parentElement!;
  }
  // The last one has something below it for as long as that is looked at.
  const end = next ? null : document.createElement("div");
  if (end) el.after(end);
  const below = next ?? end!;
  return {
    at: () => below.getBoundingClientRect().top - parent.getBoundingClientRect().top,
    end: () => end?.remove(),
  };
}

function scrolls(el: Element): boolean {
  return /auto|scroll/.test(getComputedStyle(el).overflowY);
}

function isInFlow(el: Element): boolean {
  const { display, position } = getComputedStyle(el);
  return display !== "none" && !/absolute|fixed/.test(position);
}

/** What comes at the end of a page, where nothing is below it. */
export function arrival(el: HTMLElement) {
  if (!isStill() && isInSight(el)) come(el, { opacity: [0, 1] });
}

/** The same of a part that is in the middle of a text, and goes with a key as a letter does. */
export const arrives: Comes = (el, isNew) => {
  if (isNew) arrival(el);
  return () => {};
};

/** The same of what the user sent, which comes from the box below. */
export function sending(el: HTMLElement) {
  if (isStill() || !isInSight(el)) return;
  come(el, { opacity: [0, 1], translate: [`0 ${FAR}px`, "0 0"] });
}

// What was said before can come above what is in sight.
function isInSight(el: HTMLElement): boolean {
  const { top, bottom } = el.getBoundingClientRect();
  return bottom > 0 && top < innerHeight;
}

/** Goes to where `show` scrolls a page to, as fast as what opens there does. */
export function scrollTo(page: Element, show: () => void) {
  const from = page.scrollTop;
  show();
  const to = page.scrollTop;
  if (to === from || isStill()) return;
  page.scrollTop = from;
  let last = page.scrollTop;
  const run = new Animation(new KeyframeEffect(null, null, timing("--comes")));
  run.play();
  const step = () => {
    // The user goes elsewhere.
    if (Math.abs(page.scrollTop - last) > 1) return;
    const { progress } = run.effect!.getComputedTiming();
    page.scrollTop = from + (to - from) * (progress ?? 1);
    last = page.scrollTop;
    if (progress !== null) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
