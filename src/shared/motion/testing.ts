import { vi } from "vitest";

type Move = {
  el: Element;
  frames: PropertyIndexedKeyframes;
  // How long it takes, in milliseconds.
  time: unknown;
  run: Animation;
};

// Has the page move, which it does not in the other tests (vitest.setup.ts), and gives what moves, as
// jsdom moves nothing. `ends` has all of it get to its end.
export function moves() {
  const all: Move[] = [];
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  const animate = (el: Element, frames: PropertyIndexedKeyframes, time: unknown) => {
    let tell = () => {};
    const over = () => {
      const at = all.findIndex((move) => move.run === run);
      if (at >= 0) all.splice(at, 1);
      tell();
    };
    const run = {
      finished: new Promise<void>((resolve) => {
        tell = resolve;
      }),
      finish: over,
      cancel: over,
    } as unknown as Animation;
    all.push({ el, frames, time, run });
    return run;
  };
  Element.prototype.animate = function (frames, options) {
    const { duration } = options as KeyframeAnimationOptions;
    return animate(this, frames as PropertyIndexedKeyframes, duration);
  };
  vi.stubGlobal(
    "Animation",
    class {
      effect = { getComputedTiming: () => ({ progress: null }) };
      play() {}
    },
  );
  vi.stubGlobal("KeyframeEffect", class {});

  /** What comes, and what goes out of sight. */
  const moving = () => [...new Set(all.map(({ el }) => el))];
  const coming = () => moving().filter((el) => !isGone(el));
  const going = () => moving().filter(isGone);
  const ends = async () => {
    for (const { run } of all.splice(0)) run.finish();
    await new Promise<void>((resolve) => queueMicrotask(resolve));
    await Promise.resolve();
  };
  return { all, coming, going, ends };
}

const isGone = (el: Element) => (el as HTMLElement).dataset.gone !== undefined;
