// Has the letters of an answer come one after the other, each of them fainter the younger it
// is. It works on what is drawn, and not on the text: WebKit no longer moves letters such as
// "To" together where one is in an element and the next is not, so that they would move
// again once they are all there. So a run of text stays in one element, and a mask over that
// element is what fades, from letter to letter.

// How long a letter takes to come, in milliseconds.
const FADES = 450;
// The least that two letters differ by, from 0 to 1, for both to be looked at.
const STEP = 0.02;

// Has text of its own, and is faded as it. The page puts text in one with this attribute.
const RUN = "[data-run]";
// Is drawn around text or in its place, and is as faint as the first letter in it.
const AROUND = "li, blockquote, th, td, hr, figure";

type Run = {
  element: HTMLElement;
  // The place of its first letter among all of them, and how many it has.
  from: number;
  many: number;
  // Where the letters are that were not there yet when they were looked for.
  places: Places | null;
};
// In pixels from the start of the run, as if all its lines were one: a mask goes on from
// line to line as well.
type Places = {
  // The start of the first one, if there are others before it.
  start: number | null;
  middles: { at: number; x: number }[];
};
type Around = { element: HTMLElement; at: number };

export class Ink {
  // When each letter comes, in milliseconds.
  private births: number[] = [];
  private root: HTMLElement | null = null;
  private runs: Run[] = [];
  private around: Around[] = [];

  // Takes in what is drawn now. A letter that is new comes `pace` milliseconds after the one
  // before it, and is there at once with a pace of 0.
  take(root: HTMLElement, now: number, pace: number) {
    if (root !== this.root) this.clear();
    this.root = root;
    this.runs = [];
    this.around = [];
    let count = 0;
    for (const element of root.querySelectorAll<HTMLElement>(`${RUN}, ${AROUND}`)) {
      if (!element.matches(RUN)) {
        this.around.push({ element, at: count });
        continue;
      }
      const many = element.textContent.length;
      this.runs.push({ element, from: count, many, places: null });
      count += many;
    }
    this.births.length = Math.min(this.births.length, count);
    while (this.births.length < count) {
      const before = this.births[this.births.length - 1] ?? -Infinity;
      this.births.push(pace === 0 ? -Infinity : Math.max(now, before + pace));
    }
  }

  // Has all of it be there at once, as nothing draws it any more.
  clear() {
    for (const { element } of this.runs) element.style.removeProperty("mask-image");
    for (const { element } of this.around) element.style.removeProperty("--shown");
    this.root = null;
    this.births = [];
    this.runs = [];
    this.around = [];
  }

  // Has what is not there yet come within `time` milliseconds.
  end(now: number, time: number) {
    const from = this.births.findIndex((birth) => birth > now);
    if (from < 0) return;
    const last = this.births[this.births.length - 1];
    const pace = Math.min(time, last - now) / (this.births.length - from);
    for (let at = from; at < this.births.length; at++) {
      this.births[at] = now + (at - from + 1) * pace;
    }
  }

  // Draws them as they are at a moment, and says whether all are there.
  paint(now: number): boolean {
    for (const run of this.runs) {
      const { element, from, many } = run;
      if (many === 0 || this.of(from + many - 1, now) === 1) {
        element.style.removeProperty("mask-image");
        continue;
      }
      run.places ??= placesOf(element, this.firstYoung(run, now));
      const { start, middles } = run.places;
      if (middles.length === 0) continue;
      const stops: string[] = [];
      const stop = (ink: number, x: number) => {
        stops.push(`rgb(0 0 0 / ${percent(ink)}) ${x.toFixed(1)}px`);
      };
      // All before the first stop is as that is.
      if (start !== null) stop(1, start);
      let last = 2;
      middles.forEach(({ at, x }, number) => {
        const ink = this.of(from + at, now);
        // Many can be on their way at once, when a lot arrived together.
        const isEnd = number === middles.length - 1;
        if (Math.abs(ink - last) < STEP && !isEnd) return;
        stop(ink, x);
        last = ink;
      });
      if (stops.length === 1) stops.push(stops[0]);
      element.style.setProperty("mask-image", `linear-gradient(to right, ${stops.join(", ")})`);
    }
    for (const { element, at } of this.around) {
      const ink = this.of(Math.min(at, this.births.length - 1), now);
      if (ink === 1) element.style.removeProperty("--shown");
      else element.style.setProperty("--shown", percent(ink));
    }
    return this.of(this.births.length - 1, now) === 1;
  }

  private firstYoung({ from, many }: Run, now: number): number {
    for (let at = 0; at < many; at++) if (this.of(from + at, now) < 1) return at;
    return many;
  }

  // From 0 to 1.
  private of(letter: number, now: number): number {
    const age = (now - (this.births[letter] ?? -Infinity)) / FADES;
    return 1 - (1 - Math.min(1, Math.max(0, age))) ** 2;
  }
}

function percent(ink: number): string {
  return `${(100 * ink).toFixed(1)}%`;
}

function placesOf(element: HTMLElement, first: number): Places {
  const text = element.firstChild!;
  // One for each line, and how wide those before it are.
  const lines = Array.from(element.getClientRects());
  const range = document.createRange();
  const middles: Places["middles"] = [];
  let start: number | null = null;
  let line = 0;
  let before = 0;
  for (let at = first; at < text.textContent!.length; at++) {
    range.setStart(text, at);
    range.setEnd(text, at + 1);
    const rects = range.getClientRects();
    // A space that a line ends with, or a part of a letter, has no place.
    if (rects.length === 0) continue;
    const { left, right, top, bottom } = rects[rects.length - 1];
    while (line < lines.length - 1 && (top + bottom) / 2 > lines[line].bottom) {
      before += lines[line++].width;
    }
    const from = before - lines[line].left;
    if (first > 0) start ??= from + left;
    middles.push({ at, x: from + (left + right) / 2 });
  }
  return { start, middles };
}
