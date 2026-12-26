// When the marks of the Bots in the list move, without React, as a list that is drawn again
// for each blink would cost far more than the blink. How they move is in `marks.css`.
//
// Each Bot blinks and looks elsewhere in its own time. What its box does as a whole comes
// once it is done with an answer that the user does not see, and says that alone.

import type { Row } from "./backend";

// How many seconds pass on average. Each time it is up to `VARIES` of it more or less, so
// that no beat is heard: people at rest blink about every four seconds.
const BLINKS = 4;
const LOOKS = 12;
const VARIES = 0.6;
// How often it blinks twice.
const TWICE = 0.12;
// For how many seconds it looks elsewhere, at least and at most, and how often it looks at
// something else before it looks ahead again.
const AWAY = [0.7, 2.4] as const;
const AWAY_AGAIN = 0.25;
// For so long after the last key or turn of the wheel, only the blinks go on. In milliseconds,
// like all below.
const HELD = 3000;
// The eyes look ahead again and are open before the box moves.
const READIES = 400;
// Between two boxes that move.
const PAUSE = 1000;
// Two that would blink at once would look like one thing.
const APART = 150;
// Half shut, shut to a line, and open again in two steps. Nothing is drawn in between.
const SHUT = {
  transform: ["scaleY(0.5)", "scaleY(0.16)", "scaleY(0.35)", "scaleY(0.75)", "none"],
  easing: "step-end",
};
const BLINK = 250;

type Bot = {
  // None while its row is drawn anew, as when the user renames it.
  svg: SVGElement | null;
  mark: number | null;
  blinksAt: number;
  looksAt: number;
  isAway: boolean;
};

export type Lively = ReturnType<typeof makeLively>;

export function makeLively() {
  const bots = new Map<string, Bot>();
  // The IDs of those whose boxes are to move, one after another.
  let turns: string[] = [];
  // The one whose turn it is, and what ends that.
  let moving: { id: string; svg: SVGElement | null } | null = null;
  // When the next one may get ready.
  let nextAt = 0;
  let blinkedAt = -APART;
  let heldUntil = 0;
  let isOn = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const now = () => performance.now();
  const between = (least: number, most: number) => (least + Math.random() * (most - least)) * 1000;
  const about = (seconds: number) => between(seconds * (1 - VARIES), seconds * (1 + VARIES));

  // Each begins somewhere else, not all at once.
  function begin(bot: Bot) {
    bot.blinksAt = now() + between(0, BLINKS);
    bot.looksAt = now() + between(0, LOOKS);
    bot.isAway = false;
  }

  function blink({ svg }: Bot) {
    const twice = Math.random() < TWICE;
    for (const eyes of svg?.querySelectorAll(".blink") ?? []) {
      eyes.animate(SHUT, BLINK);
      if (twice) eyes.animate(SHUT, { duration: BLINK, delay: BLINK + 120 });
    }
  }

  function halt(svg: SVGElement | null) {
    for (const is of svg?.getAnimations({ subtree: true }) ?? []) is.cancel();
  }

  function lookAhead(bot: Bot) {
    bot.isAway = false;
    if (bot.svg) delete bot.svg.dataset.look;
  }

  function look(bot: Bot, at: number) {
    if (at < heldUntil) {
      bot.looksAt = heldUntil + between(0, LOOKS);
    } else if (bot.isAway && Math.random() >= AWAY_AGAIN) {
      lookAhead(bot);
      bot.looksAt = at + about(LOOKS);
    } else {
      const to = bot.svg?.dataset.look;
      const other = to === "a" ? "b" : "a";
      if (bot.svg) bot.svg.dataset.look = to ? other : Math.random() < 0.5 ? "a" : "b";
      bot.isAway = true;
      bot.looksAt = at + between(...AWAY);
    }
  }

  // Goes on with the next one.
  function done() {
    const bot = moving && bots.get(moving.id);
    if (moving?.svg) {
      delete moving.svg.dataset.play;
      nextAt = now() + PAUSE - READIES;
    }
    moving = null;
    if (bot) {
      bot.blinksAt = now() + between(0.5, BLINKS);
      bot.looksAt = now() + about(LOOKS);
    }
    plan();
  }

  async function move() {
    const id = turns.shift()!;
    const bot = bots.get(id)!;
    const mine = { id, svg: null as SVGElement | null };
    moving = mine;
    lookAhead(bot);
    await new Promise((ready) => setTimeout(ready, READIES));
    if (moving !== mine) return;
    const { svg } = bot;
    if (!svg) return done();
    mine.svg = svg;
    // The second of two blinks can be under way, and would go before what is its own.
    halt(svg);
    svg.dataset.play = "";
    await Promise.allSettled(svg.getAnimations({ subtree: true }).map((is) => is.finished));
    if (moving === mine) done();
  }

  // It does not move for what the user knows by now, or what is over.
  function drop(id: string) {
    turns = turns.filter((turn) => turn !== id);
    if (moving?.id === id && !moving.svg) done();
  }

  function tick() {
    const at = now();
    for (const [id, bot] of bots) {
      if (id === moving?.id) continue;
      if (at >= bot.blinksAt) {
        if (at - blinkedAt < APART) {
          bot.blinksAt = at + between(0.15, 0.4);
        } else {
          blink(bot);
          blinkedAt = at;
          bot.blinksAt = at + about(BLINKS);
        }
      }
      if (at >= bot.looksAt) look(bot, at);
    }
    if (!moving && turns.length > 0 && at >= nextAt) void move();
    plan();
  }

  // One timer for all, for what comes next.
  function plan() {
    clearTimeout(timer);
    if (!isOn) return;
    const next = [...bots].flatMap(([id, bot]) =>
      id === moving?.id ? [] : [bot.blinksAt, bot.looksAt],
    );
    if (!moving && turns.length > 0) next.push(nextAt);
    if (next.length > 0) timer = setTimeout(tick, Math.max(0, Math.min(...next) - now()));
  }

  return {
    // The mark of a Bot is in the page, until what this gives back is called.
    draws(id: string, svg: SVGElement) {
      const known = bots.get(id);
      const bot = known ?? { svg, mark: null, blinksAt: 0, looksAt: 0, isAway: false };
      bot.svg = svg;
      if (!known) {
        begin(bot);
        bots.set(id, bot);
      }
      plan();
      return () => {
        if (bot.svg === svg) {
          bot.svg = null;
          bot.isAway = false;
        }
        if (moving?.svg === svg) done();
      };
    },
    // What the list shows now.
    follow(rows: readonly Pick<Row, "id" | "mark" | "unread" | "atWork">[]) {
      const there = new Map(rows.map((row) => [row.id, row]));
      for (const [id, bot] of bots) {
        const row = there.get(id);
        const looksOther = row !== undefined && bot.mark !== null && bot.mark !== row.mark;
        if (row) bot.mark = row.mark;
        else bots.delete(id);
        if (!row || looksOther || !row.unread || row.atWork) drop(id);
        if ((!row || looksOther) && moving?.id === id) done();
      }
      plan();
    },
    // The Bot is done with an answer that the user does not see.
    answered(id: string) {
      if (!isOn || now() < heldUntil || !bots.has(id)) return;
      // It says so already.
      if (moving?.id === id || turns.includes(id)) return;
      turns.push(id);
      plan();
    },
    // The user writes or scrolls, and nothing is to draw their eyes away.
    hold() {
      heldUntil = now() + HELD;
      turns = [];
      if (moving && !moving.svg) done();
      for (const bot of bots.values()) lookAhead(bot);
    },
    start() {
      if (isOn) return;
      isOn = true;
      for (const bot of bots.values()) begin(bot);
      plan();
    },
    // All is still at once.
    stop() {
      if (!isOn) return;
      isOn = false;
      clearTimeout(timer);
      turns = [];
      if (moving?.svg) delete moving.svg.dataset.play;
      moving = null;
      for (const bot of bots.values()) {
        lookAhead(bot);
        halt(bot.svg);
      }
    },
  };
}
