// When the marks of the Bots move, in the list and on the box to write in, without React, as
// a list that is drawn again for each blink would cost far more than the blink. How they move
// is in `marks.css`.
//
// A blink and a look elsewhere are a few pictures, as in a drawn film. Those of all Bots change
// at the same moments, `PICTURE` apart: each time costs about the same, however many change.
//
// Each Bot blinks and looks elsewhere in its own time. What its box does as a whole comes
// once it is done with an answer that the user does not see, and says that alone.

import type { Row } from "../backend";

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
const PICTURE = 62.5;
// Two that would blink at once would look like one thing.
const APART = 2 * PICTURE;
// How far the eyes are open: half shut, shut to a line, and open again.
const BLINK = [0.5, 0.16, 0.35, 0.75, 1];

type Bot = {
  // None while its row is drawn anew, as when the user renames it.
  svg: SVGElement | null;
  // Its large mark on the box to write in, which shuts its eyes along with the other one.
  perched: SVGElement | null;
  mark: number | null;
  blinksAt: number;
  looksAt: number;
  // Which of the two places in `marks.css` it looks at, if not ahead.
  looks: "a" | "b" | null;
  // How far it has turned to each.
  turned: { a: number; b: number };
  // The pictures that are still to come.
  blink: number[];
  turn: { a: number; b: number }[];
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
  let drawnAt = -PICTURE;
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
  }

  function botOf(id: string): Bot {
    const known = bots.get(id);
    if (known) return known;
    const bot: Bot = {
      svg: null,
      perched: null,
      mark: null,
      blinksAt: 0,
      looksAt: 0,
      looks: null,
      turned: { a: 0, b: 0 },
      blink: [],
      turn: [],
    };
    begin(bot);
    bots.set(id, bot);
    return bot;
  }

  function open(svg: SVGElement | null, far: number) {
    for (const eyes of svg?.querySelectorAll<SVGElement>(".blink") ?? []) {
      eyes.style.transform = far === 1 ? "" : `scaleY(${far})`;
    }
  }

  function openBoth(bot: Bot, far: number) {
    open(bot.svg, far);
    open(bot.perched, far);
  }

  function turn(bot: Bot, to: Bot["turned"]) {
    bot.turned = to;
    for (const eyes of bot.svg?.querySelectorAll<SVGElement>(".look") ?? []) {
      for (const place of ["a", "b"] as const) {
        if (to[place] === 0) eyes.style.removeProperty(`--${place}`);
        else eyes.style.setProperty(`--${place}`, `${to[place]}`);
      }
    }
  }

  // As it is drawn.
  function rest(bot: Bot) {
    bot.blink = [];
    bot.turn = [];
    bot.looks = null;
    openBoth(bot, 1);
    turn(bot, { a: 0, b: 0 });
  }

  function lookAt(bot: Bot, place: Bot["looks"]) {
    if (bot.looks === place) return;
    bot.looks = place;
    const from = bot.turned;
    const to = { a: place === "a" ? 1 : 0, b: place === "b" ? 1 : 0 };
    bot.turn = [1 / 3, 2 / 3, 1].map((part) => ({
      a: from.a + (to.a - from.a) * part,
      b: from.b + (to.b - from.b) * part,
    }));
  }

  // The next picture of what is under way.
  function draw(bot: Bot) {
    const far = bot.blink.shift();
    if (far !== undefined) openBoth(bot, far);
    const to = bot.turn.shift();
    if (to) turn(bot, to);
  }

  function look(bot: Bot, at: number) {
    if (at < heldUntil) {
      bot.looksAt = heldUntil + between(0, LOOKS);
    } else if (bot.looks && Math.random() >= AWAY_AGAIN) {
      lookAt(bot, null);
      bot.looksAt = at + about(LOOKS);
    } else {
      const either = Math.random() < 0.5 ? "a" : "b";
      lookAt(bot, bot.looks ? (bot.looks === "a" ? "b" : "a") : either);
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
    lookAt(bot, null);
    plan();
    await new Promise((ready) => setTimeout(ready, READIES));
    if (moving !== mine) return;
    const { svg } = bot;
    if (!svg) return done();
    mine.svg = svg;
    // The second of two blinks can be under way.
    rest(bot);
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
    const at = nearest(now());
    drawnAt = at;
    const others = [...bots].flatMap(([id, bot]) => (id === moving?.id ? [] : [bot]));
    for (const bot of others) if (at >= bot.looksAt) look(bot, at);
    // The one that has waited the longest, so that none waits for ever where there are many.
    const [next] = others.sort((one, other) => one.blinksAt - other.blinksAt);
    if (next && at >= next.blinksAt && at - blinkedAt >= APART) {
      next.blink = Math.random() < TWICE ? [...BLINK, 1, ...BLINK] : [...BLINK];
      next.blinksAt = at + about(BLINKS);
      blinkedAt = at;
    }
    for (const bot of bots.values()) draw(bot);
    if (!moving && turns.length > 0 && at >= nextAt) void move();
    plan();
  }

  const nearest = (time: number) => Math.round(time / PICTURE) * PICTURE;

  // One timer for the eyes of all, for what comes next.
  function plan() {
    clearTimeout(timer);
    if (!isOn) return;
    const next = [...bots].flatMap(([id, bot]) =>
      id === moving?.id ? [] : [Math.max(bot.blinksAt, blinkedAt + APART), bot.looksAt],
    );
    if (!moving && turns.length > 0) next.push(nextAt);
    if ([...bots.values()].some(({ blink, turn }) => blink.length + turn.length > 0)) next.push(0);
    if (next.length === 0) return;
    // Not twice at the same moment.
    const soonest = Math.max(Math.min(...next), drawnAt + PICTURE, now());
    const at = Math.ceil(soonest / PICTURE) * PICTURE;
    timer = setTimeout(tick, Math.max(0, at - now()));
  }

  return {
    // The mark of a Bot is in the page, until what this gives back is called.
    draws(id: string, svg: SVGElement) {
      const bot = botOf(id);
      bot.svg = svg;
      plan();
      return () => {
        if (bot.svg === svg) {
          rest(bot);
          bot.svg = null;
        }
        if (moving?.svg === svg) done();
      };
    },
    // The Bot stands on the box to write in, until what this gives back is called.
    perches(id: string, svg: SVGElement) {
      const bot = botOf(id);
      bot.perched = svg;
      plan();
      return () => {
        // It goes down with its eyes open, and the one in the list goes on with its blink.
        open(svg, 1);
        if (bot.perched === svg) bot.perched = null;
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
        // The eyes are others too, and look ahead.
        if (looksOther) rest(bot);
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
      for (const bot of bots.values()) lookAt(bot, null);
      plan();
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
      for (const bot of bots.values()) rest(bot);
    },
  };
}
