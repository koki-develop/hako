import { useCallback, useEffect, useRef, useState } from "react";

import { windowReady } from "../backend";
import {
  answerBot,
  botsInFront,
  earlierWithBot,
  followBots,
  keepChoosing,
  keepDraft,
  type News,
  openBot,
  type Row,
  sayToBot,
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
  // What is written to each Bot and not sent.
  drafts: Record<string, string>;
  // What is chosen of what they ask, by the IDs of the items.
  choosings: Record<string, Asked>;
};

const NOTHING: BotsNow = { rows: [], open: null, talk: null, drafts: {}, choosings: {} };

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
    let timer: ReturnType<typeof setTimeout> | undefined;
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
      } = await followBots((news) => {
        waiting.push(news);
        if (!begun) return;
        if (!onlyWrites(news)) draw();
        else timer ??= setTimeout(draw, GATHERED);
      });
      setNow((now) => ({ ...now, rows, drafts, choosings }));
      begun = true;
      draw();
      if (first !== null) await open(first);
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

  const draft = useCallback((id: string, text: string) => {
    setNow((now) => ({ ...now, drafts: { ...now.drafts, [id]: text } }));
    void keepDraft(id, text);
  }, []);

  const choose = useCallback((item: string, asked: Asked) => {
    setNow((now) => ({ ...now, choosings: { ...now.choosings, [item]: asked } }));
    void keepChoosing(item, asked);
  }, []);

  const say = useCallback(async (id: string, text: string, answers: boolean) => {
    const said = await sayToBot(id, text, answers);
    // Its box can be gone by now, and not empty itself.
    if (said) {
      setNow((now) =>
        now.drafts[id] === text ? { ...now, drafts: { ...now.drafts, [id]: "" } } : now,
      );
    }
    return said;
  }, []);

  return {
    ...now,
    onOpen: open,
    onMore: more,
    onDraft: draft,
    onSay: say,
    onAnswer: answerBot,
    onChoosing: choose,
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
  return { ...now, talk: told(now.talk, now.open, news) };
}
