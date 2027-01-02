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
// How many letters in something take too long to lay out or to draw again and again.
const LONG = 10_000;

// What goes out of sight, and how to end that.
const going = new Map<HTMLElement, () => void>();
// What comes in sight or to its place, and how high it gets when that is not how high it is.
const coming = new Map<Animation, { el: HTMLElement; to: number | undefined }>();
// While nothing that closes is to be seen, as while a window hides.
let isAtOnce = false;
// Who waits for all of it to be over, or for all that is in something.
let waiting: { within?: Element; tell: () => void }[] = [];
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

// Out of sight nothing gets to its end, and would move once the page is seen again.
export function isStill(): boolean {
  return isAtOnce || document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function timing(name: "--comes" | "--goes"): KeyframeAnimationOptions {
  const style = getComputedStyle(document.documentElement);
  // The build writes 200ms as .2s.
  const time = style.getPropertyValue(name).trim();
  return {
    duration: Number.parseFloat(time) * (time.endsWith("ms") ? 1 : 1000),
    easing: style.getPropertyValue("--curve").trim(),
  };
}

/** Ends at once all that goes, and what changes its height. */
export function settle() {
  for (const end of going.values()) end();
  for (const run of coming.keys()) run.finish();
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
export function isMoving(within?: Element): boolean {
  const moving = [...going.keys(), ...[...coming.values()].map(({ el }) => el)];
  return moving.some((el) => within === undefined || within.contains(el));
}

/** Whether something is a part of the page, and not only seen going out of it. */
export function isThere(el: Element): boolean {
  return el.isConnected && el.closest("[data-gone]") === null;
}

/** Once nothing moves any more. */
export function whenStill(within?: Element): Promise<void> {
  if (!isMoving(within)) return Promise.resolve();
  return new Promise((tell) => waiting.push({ within, tell }));
}

/** Where an element ends in the window, or will once it does not move. */
export function bottomOf(el: HTMLElement): number {
  const to = [...coming.values()].find((one) => one.el === el)?.to;
  if (to === undefined) return el.getBoundingClientRect().bottom;
  return el.offsetParent!.getBoundingClientRect().top + el.offsetTop + to;
}

function over() {
  const told = new Set(waiting.filter(({ within }) => !isMoving(within)));
  waiting = waiting.filter((one) => !told.has(one));
  for (const { tell } of told) tell();
}

type Coming = {
  // How high it gets.
  to?: number;
  // Together with what moves it already.
  isAlong?: boolean;
  // As fast as what makes room for it goes.
  goes?: boolean;
};

export function come(
  el: HTMLElement,
  frames: PropertyIndexedKeyframes,
  { to, isAlong = false, goes = false }: Coming = {},
): Animation {
  const composite = isAlong ? "add" : "replace";
  const run = el.animate(frames, { ...timing(goes ? "--goes" : "--comes"), composite });
  coming.set(run, { el, to });
  const end = () => {
    if (coming.delete(run)) over();
  };
  run.finished.then(end, end);
  return run;
}

/** Whether something comes to its place. */
export function isComing(el: HTMLElement): boolean {
  return [...coming.values()].some((one) => one.el === el);
}

/** How much of it is in sight, from 0 to 1. */
export function seen(el: HTMLElement): number {
  return Number.parseFloat(getComputedStyle(el).opacity);
}

type Going = {
  // How much of it was in sight, when that is known already.
  from?: number;
  // Where it is put back, when that is not where it was.
  into?: HTMLElement;
  // What it needs to look there as it did.
  place?: Partial<CSSStyleDeclaration>;
  frames: (el: HTMLElement, from: number) => PropertyIndexedKeyframes;
};

/**
 * Puts what React is about to take out back in its place once it has, and has it go out of sight.
 * It is the element itself, as a copy would load its pictures again, or its frame alone where a long
 * text is in it.
 */
export function go(out: HTMLElement, { into, place, frames, ...was }: Going) {
  if (isStill()) return;
  const parent = into ?? out.parentElement!;
  const after: ChildNode[] = [];
  for (let next = into ? null : out.nextSibling; next; next = next.nextSibling) after.push(next);
  const from = was.from ?? seen(out);
  const el = isLong(out) ? frameOf(out) : out;
  const scrolled = scrollsOf(out);
  queueMicrotask(() => {
    // It went with all that is around it, or did not go: in development, React ends each effect
    // once to try it.
    if (!parent.isConnected || out.isConnected) return;
    // It is no part of the page any more, by its name either.
    for (const name of ["role", "aria-live", "aria-modal"]) el.removeAttribute(name);
    for (const named of [el, ...el.querySelectorAll("[id]")]) named.removeAttribute("id");
    el.inert = true;
    el.setAttribute("aria-hidden", "true");
    el.dataset.gone = "";
    Object.assign(el.style, place);
    // What was right after it can go with it.
    parent.insertBefore(el, after.find(({ parentNode }) => parentNode === parent) ?? null);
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

export function isLong(el: HTMLElement): boolean {
  return el.textContent.length > LONG;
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
  const boxes: Element[] = [el, ...el.querySelectorAll("[tabindex], [role=listbox]")];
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
  come(el, { opacity: [0, 1], scale: [small, 1] }, { to: height });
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

/**
 * The place of the actions of the launcher (ActionsPlace.tsx), from the corner that is next to the
 * button for them, with a key as well.
 */
export function actions(el: HTMLElement): Leave {
  if (!isStill()) grow(el, { x: el.offsetWidth, y: el.matches(BELOW) ? 0 : el.offsetHeight });
  return () => {
    // It is another one where they are no longer said to be below (actions.css).
    for (const child of el.children as HTMLCollectionOf<HTMLElement>)
      child.style.boxShadow = getComputedStyle(child).boxShadow;
    go(el, { place: placeOf(el), frames: fades });
  };
}

// What React took out of a place, until it is known whether something else takes that.
let taken: { parent: Element; height: number } | null = null;

/**
 * What takes the place of something else in the same moment is the same frame with something else in
 * it, so that only its height changes. What comes or goes with its place does nothing of its own.
 */
export function takesPlace(el: HTMLElement): Leave {
  const [was, height] = [taken, el.offsetHeight];
  if (was !== null && was.parent === el.parentElement) {
    taken = null;
    if (!isStill()) {
      come(
        el,
        { height: [`${was.height}px`, `${height}px`], overflow: ["hidden", "hidden"] },
        { to: height },
      );
      for (const child of el.children) child.animate({ opacity: [0, 1] }, timing("--comes"));
    }
  }
  return () => {
    const mine = { parent: el.parentElement!, height: el.offsetHeight };
    taken = mine;
    queueMicrotask(() => {
      if (taken === mine) taken = null;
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

/* In a box, with something below that it pushes down */

/**
 * What comes in a box that gets higher for it, and pushes down what is below it as it comes in sight
 * from its top. In a page that has no edge around it, it is `slide` (slide.ts).
 * It is as high as it will be from the start, and what is below lies on it. So what is in it is laid
 * out once, and is not squeezed.
 */
export const fold: Comes = (el, isNew) => {
  // Once all that comes with it is there and went where it is to be.
  let runs: Animation[] = [];
  if (isNew && !isStill()) {
    queueMicrotask(() => {
      if (el.isConnected) runs = unfold(el);
    });
  }
  return () => {
    const from = seen(el);
    for (const run of runs) run.cancel();
    go(el, { from, frames: (el, from) => folding(el, from, 0).frames });
  };
};

function unfold(el: HTMLElement): Animation[] {
  const from = takenUp(el);
  const { frames, room } = folding(el, from, 1);
  // A page that scrolls is as long as it will be from the start too, so that it stays where it was
  // scrolled to for this.
  const page = el.closest<HTMLElement>("[data-scrolled]");
  // react-doctor-disable-next-line react-doctor/no-layout-property-animation
  const longer = { paddingBottom: [`${room * (1 - from)}px`, "0px"] };
  return [come(el, frames), ...(page ? [come(page, longer, { isAlong: true })] : [])];
}

/**
 * How much of something is in sight as it opens again while it still closes, which it goes on from.
 * One row of a list is another one.
 */
export function takenUp(el: HTMLElement): number {
  const near = el.matches("li") ? [] : [el.previousElementSibling, el.nextElementSibling];
  const was = near.find(
    (near) => near instanceof HTMLElement && going.has(near) && near.className === el.className,
  ) as HTMLElement | undefined;
  if (!was) return 0;
  const from = seen(was);
  going.get(was)!();
  return from;
}

/** How it goes from a part of it in sight to another, and how much room it takes. */
export function folding(el: HTMLElement, from: number, to: number) {
  const below = belowOf(el);
  const own = Number.parseFloat(getComputedStyle(el).marginBottom);
  const { offsetHeight: height, offsetWidth: width } = el;
  const whole = below.at();
  // Out of the way and as wide as it is, so that a long text in it is not laid out again.
  const { style } = el;
  const { position, boxSizing, width: ownWidth } = style;
  Object.assign(style, { position: "absolute", boxSizing: "border-box", width: `${width}px` });
  const without = below.at();
  Object.assign(style, { position, boxSizing, width: ownWidth });
  const room = whole - without;
  // Margins that meet are one, so the first try can be off by one of them.
  el.style.marginBottom = `${own - room}px`;
  const none = own - room - (below.at() - without);
  el.style.marginBottom = "";
  below.end();
  const at = (part: number) => ({
    margin: `${none + (own - none) * part}px`,
    clip: clipOf(height * (1 - part)),
  });
  const [first, last] = [at(from), at(to)];
  return {
    room,
    none,
    frames: {
      opacity: [from, to],
      marginBottom: [first.margin, last.margin],
      clipPath: [first.clip, last.clip],
    },
  };
}

/** Has as much of the bottom of something out of sight. */
export function clipOf(bottom: number): string {
  return `inset(-4px ${-AROUND}px ${bottom}px ${-AROUND}px)`;
}

/** Where what is below an element begins, seen from what it is in. */
function belowOf(el: HTMLElement) {
  const parent = el.parentElement!;
  let next: Element | null = null;
  let last: Element = el;
  for (let up: Element = el; !next && !scrolls(up) && up !== document.body;) {
    last = up;
    next = up.nextElementSibling;
    while (next && !isInFlow(next)) next = next.nextElementSibling;
    up = up.parentElement!;
  }
  // The last one has something below all that it is in, for as long as that is looked at.
  const end = next ? null : document.createElement("div");
  if (end) last.after(end);
  const below = next ?? end!;
  return {
    at: () => below.getBoundingClientRect().top - parent.getBoundingClientRect().top,
    end: () => end?.remove(),
  };
}

export function scrolls(el: Element): boolean {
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
