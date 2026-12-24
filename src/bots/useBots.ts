import { useCallback, useEffect, useRef, useState } from "react";

import { windowReady } from "../backend";
import {
  botsInFront,
  earlierWithBot,
  followBots,
  keepDraft,
  type News,
  openBot,
  type Row,
  sayToBot,
} from "./backend";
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
};

// The Bots as Rust tells of them, and what the user does with them.
export function useBots() {
  const [now, setNow] = useState<BotsNow>({ rows: [], open: null, talk: null, drafts: {} });

  const open = useCallback(async (id: string) => {
    // What comes of the one before is of no use from here on.
    setNow((now) => ({ ...now, open: id, talk: now.talk?.bot === id ? now.talk : null }));
    await openBot(id);
  }, []);

  useEffect(() => {
    let waiting: News[] = [];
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
      } = await followBots((news) => {
        waiting.push(news);
        if (!onlyWrites(news)) draw();
        else timer ??= setTimeout(draw, GATHERED);
      });
      setNow((now) => ({ ...now, rows, drafts }));
      if (first !== null) await open(first);
    };
    void begin().finally(windowReady);
    return () => clearTimeout(timer);
  }, [open]);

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

  // The first item that something earlier was asked for, so that it is asked once.
  const asked = useRef("");
  const more = useCallback(async ({ bot, items }: Talk) => {
    const first = items[0]?.id;
    if (first === undefined || asked.current === first) return;
    asked.current = first;
    const earlier = await earlierWithBot(bot, first);
    if (earlier.length > 0) {
      setNow((now) => ({ ...now, talk: withEarlier(now.talk, bot, earlier) }));
    }
  }, []);

  const draft = useCallback((id: string, text: string) => {
    setNow((now) => ({ ...now, drafts: { ...now.drafts, [id]: text } }));
    void keepDraft(id, text);
  }, []);

  return { ...now, onOpen: open, onMore: more, onDraft: draft, onSay: sayToBot };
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
