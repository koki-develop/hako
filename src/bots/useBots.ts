import { useCallback, useEffect, useRef, useState } from "react";

import { windowReady } from "../backend";
import {
  answerBot,
  botsInFront,
  chooseForBot,
  commandsOfBot,
  earlierWithBot,
  followBots,
  keepChoosing,
  keepDraft,
  type News,
  openBot,
  readQueueNow,
  type Returned,
  type Row,
  sayToBot,
  stopBot,
  takeOutOfQueue,
} from "./backend";
import type { Asked } from "./choosing";
import { type Talk, told, withEarlier } from "./talk";

// How long what Claude writes is gathered before it is drawn, in milliseconds: about as
// long as a picture on the screen. It comes in many small pieces.
const GATHERED = 16;

export type BotsNow = {
  rows: Row[];
  open: string | null;
  talk: Talk | null;
  // Counts how often the user came from outside the window, to see what is new.
  came: number;
  // What is written to each Bot and not sent.
  drafts: Record<string, string>;
  // What is chosen of what they ask, by the IDs of the items.
  choosings: Record<string, Asked>;
  // What goes back into the drafts, once the box to write in is there.
  returned: Record<string, Returned[]>;
  // The highest number that is in the draft of each.
  took: Record<string, number>;
};

const NOTHING: BotsNow = {
  rows: [],
  open: null,
  talk: null,
  came: 0,
  drafts: {},
  choosings: {},
  returned: {},
  took: {},
};

// The Bots as Rust tells of them, and what the user does with them.
export function useBots() {
  const [now, setNow] = useState(NOTHING);

  const open = useCallback(async (id: string) => {
    // What comes of the one before is of no use from here on.
    setNow((now) => ({ ...now, open: id, talk: now.talk?.bot === id ? now.talk : null }));
    await openBot(id);
  }, []);

  useEffect(() => {
    let waiting: News[] = [];
    // What comes before the rows are there is newer than they are.
    let begun = false;
    // The one to go to, once they are.
    let goesTo: string | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const goTo = async (bot: string) => {
      setNow((now) => ({ ...now, came: now.came + 1 }));
      await open(bot);
    };
    const draw = () => {
      clearTimeout(timer);
      timer = undefined;
      const news = waiting;
      waiting = [];
      setNow((now) => news.reduce(after, now));
    };
    const begin = async () => {
      const {
        rows,
        open: first,
        drafts,
        choosings,
        returned,
      } = await followBots((news) => {
        if (news.type === "goTo") {
          if (begun) void goTo(news.bot);
          else goesTo = news.bot;
          return;
        }
        waiting.push(news);
        if (!begun) return;
        if (!onlyWrites(news)) draw();
        else timer ??= setTimeout(draw, GATHERED);
      });
      setNow((now) => ({ ...now, rows, drafts, choosings, returned }));
      begun = true;
      draw();
      const to = goesTo ?? first;
      if (to !== null) await open(to);
    };
    void begin();
    return () => clearTimeout(timer);
  }, [open]);

  // The conversation comes after the answer to what opened it.
  const drawn = now.talk !== null;
  useEffect(() => {
    if (drawn) void document.fonts.ready.then(windowReady);
  }, [drawn]);

  useEffect(() => {
    const onFocus = () => void botsInFront(true);
    const onBlur = () => void botsInFront(false);
    if (document.hasFocus()) onFocus();
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  // The first item that something earlier is on its way for.
  const asked = useRef("");
  const more = useCallback(async ({ bot, items, whole }: Talk) => {
    const first = items[0]?.id;
    if (first === undefined || whole || asked.current === first) return;
    asked.current = first;
    const earlier = await earlierWithBot(bot, first);
    if (asked.current === first) asked.current = "";
    setNow((now) => ({ ...now, talk: withEarlier(now.talk, bot, first, earlier) }));
  }, []);

  const draft = useCallback((id: string, text: string, took: number | null) => {
    setNow((now) => {
      const drafts = { ...now.drafts, [id]: text };
      if (took === null) return { ...now, drafts };
      const returned = (now.returned[id] ?? []).filter(({ number }) => number !== took);
      const all = { ...now.took, [id]: Math.max(took, now.took[id] ?? 0) };
      return { ...now, drafts, returned: { ...now.returned, [id]: returned }, took: all };
    });
    void keepDraft(id, text, took !== null && took > 0 ? took : null);
  }, []);

  const choose = useCallback((item: string, asked: Asked) => {
    setNow((now) => ({ ...now, choosings: { ...now.choosings, [item]: asked } }));
    void keepChoosing(item, asked);
  }, []);

  // Each one that was not sent has a number of its own, below those of Rust.
  const refused = useRef(0);
  const say = useCallback(async (id: string, text: string, answers: boolean) => {
    const said = await sayToBot(id, text, answers).catch(() => false);
    // It goes back like what a Bot gives back, which Rust does not have.
    const back = { bot: id, type: "returned", value: { number: --refused.current, text } } as const;
    if (!said) setNow((now) => after(now, back));
  }, []);

  return {
    ...now,
    onOpen: open,
    onMore: more,
    onDraft: draft,
    onSay: say,
    onAnswer: answerBot,
    onChoosing: choose,
    onStop: stopBot,
    onNow: readQueueNow,
    onTakeOut: takeOutOfQueue,
    onChoose: chooseForBot,
    onFind: commandsOfBot,
  };
}

function onlyWrites(news: News): boolean {
  return news.type === "changed" && news.value.every(({ type }) => type === "writes");
}

function after(now: BotsNow, news: News): BotsNow {
  if (news.type === "row") {
    const rows = now.rows.map((row) => (row.id === news.bot ? news.value : row));
    return { ...now, rows };
  }
  if (news.type === "returned") {
    const before = now.returned[news.bot] ?? [];
    // It can be what the page began with.
    const { number } = news.value;
    const had = Math.max(now.took[news.bot] ?? 0, ...before.map((back) => back.number));
    if (number > 0 && number <= had) return now;
    return { ...now, returned: { ...now.returned, [news.bot]: [...before, news.value] } };
  }
  return { ...now, talk: told(now.talk, now.open, news) };
}
