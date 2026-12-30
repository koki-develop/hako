import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";

import { windowReady } from "../shared/page/backend";
import type { Asked } from "./asking/choosing";
import type { Filled } from "./asking/filling";
import {
  answerBot,
  botOf,
  botsInFront,
  type Changes,
  chooseForBot,
  commandsOfBot,
  deleteBot,
  deleteSchedule,
  earlierWithBot,
  expandBot,
  followBots,
  freeMark,
  goOnWithBot,
  keepChoosing,
  keepDraft,
  keepFilled,
  makeBot,
  type News,
  openBot,
  openPageOfQuestion,
  openSettingsOfBot,
  type Part,
  pauseSchedule,
  readQueueNow,
  type Returned,
  type Row,
  sayToBot,
  type Setup,
  setUpBot,
  setupOfBot,
  stopBot,
  takeOutOfQueue,
} from "./backend";
import { type Draft, withoutLoading } from "./composer/parts";
import { type Talk, told, withEarlier } from "./conversation/talk";
import { useLively } from "./marks/useLively";

// How long what Claude writes is gathered before it is drawn, in milliseconds: about as
// long as a picture on the screen. It comes in many small pieces.
const GATHERED = 16;

export type BotsNow = {
  // Whether the rows are there. There can be none, and none is open then.
  begun: boolean;
  rows: Row[];
  open: string | null;
  talk: Talk | null;
  // Counts how often the user came from outside the window, to see what is new.
  came: number;
  // What is written to each Bot and not sent.
  drafts: Record<string, Draft>;
  // What is chosen of what they ask, by the IDs of the items.
  choosings: Record<string, Asked>;
  // What is filled in for MCP servers since the window opened, by the IDs of the questions.
  filled: Record<string, Filled>;
  // What goes back into the drafts, once the box to write in is there.
  returned: Record<string, Returned[]>;
  // The highest number that is in the draft of each.
  took: Record<string, number>;
};

const NOTHING: BotsNow = {
  begun: false,
  rows: [],
  open: null,
  talk: null,
  came: 0,
  drafts: {},
  choosings: {},
  filled: {},
  returned: {},
  took: {},
};

type Asks = { mark: number } | ({ bot: string } & Setup) | null;

// The Bots as Rust tells of them, and what the user does with them.
export function useBots() {
  const [now, setNow] = useState(NOTHING);
  const lively = useLively(now.rows);

  // What the user asked for in the place of the conversation: to make a Bot, which gets the
  // mark when they choose no other, or to see what one is.
  const [asks, setAsks] = useState<Asks>(null);
  const isNone = now.begun && now.open === null;
  const making = isNone || (asks !== null && "mark" in asks);
  const nextMark = !isNone && asks !== null && "mark" in asks ? asks.mark : 0;
  const shown = making || asks === null || "mark" in asks ? null : asks;
  const row = now.rows.find(({ id }) => id === shown?.bot);
  const setup = shown && row ? { ...shown, row } : null;
  // What the user asked for last, as the answer can come after they went on.
  const turn = useRef(0);
  const askFor = useCallback((asks: Asks) => {
    turn.current += 1;
    setAsks(asks);
  }, []);

  const show = useCallback(async (id: string) => {
    // What comes of the one before is of no use from here on.
    setNow((now) => ({ ...now, open: id, talk: now.talk?.bot === id ? now.talk : null }));
    await openBot(id);
  }, []);
  const open = useCallback(
    (id: string) => {
      askFor(null);
      return show(id);
    },
    [askFor, show],
  );
  // What changed of what the Bots are since the user last asked to see one, by their IDs.
  const setups = useRef(new Map<string, Partial<Setup>>());
  const changed = useEffectEvent((id: string, what: Partial<Setup>) => {
    setups.current.set(id, { ...setups.current.get(id), ...what });
    setAsks((asks) => withSetup(asks, id, () => what));
  });
  const askSetup = useCallback(async (id: string) => {
    const mine = ++turn.current;
    const setup = await readSetup(id, setups.current);
    if (turn.current === mine) setAsks({ bot: id, ...setup });
  }, []);
  const seeSetup = useEffectEvent((id: string) => askSetup(id));
  const answered = useEffectEvent((id: string) => lively.answered(id));
  const goTo = useEffectEvent((id: string) => {
    setNow((now) => ({ ...now, came: now.came + 1 }));
    void open(id);
  });

  useEffect(() => {
    let waiting: News[] = [];
    // What comes before the rows are there is newer than they are.
    let begun = false;
    // The one to go to, once they are.
    let goesTo: string | null = null;
    // The one to show the settings of. Nothing was said of that while it is not there.
    let setsUp: string | null | undefined;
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
        open: first,
        setup: setupFirst,
        ...known
      } = await followBots((news) => {
        if (news.type === "goTo") {
          if (begun) goTo(news.bot);
          else [goesTo, setsUp] = [news.bot, null];
          return;
        }
        if (news.type === "answered") {
          if (begun) answered(news.bot);
          return;
        }
        if (news.type === "task") {
          changed(news.bot, { task: news.value });
          return;
        }
        if (news.type === "schedules") {
          changed(news.bot, { schedules: news.value });
          return;
        }
        if (news.type === "setup") {
          if (begun) void seeSetup(news.bot);
          else setsUp = news.bot;
          return;
        }
        waiting.push(news);
        if (!begun) return;
        if (!onlyWrites(news)) draw();
        else timer ??= setTimeout(draw, GATHERED);
      });
      setNow((now) => ({ ...now, ...known, begun: true }));
      begun = true;
      draw();
      const sees = setsUp === undefined ? setupFirst : setsUp;
      // First, so that the conversation behind it is never in sight.
      if (sees !== null) await seeSetup(sees).catch(() => {});
      const to = goesTo ?? first;
      if (to !== null) await show(to);
    };
    void begin();
    return () => clearTimeout(timer);
  }, [show]);

  // Whether the conversation is in sight, if there is one.
  const isTalking = !making && setup === null;

  // The conversation comes after the answer to what opened it.
  const drawn = now.talk !== null || !isTalking;
  useEffect(() => {
    if (drawn) void document.fonts.ready.then(windowReady);
  }, [drawn]);

  useEffect(() => {
    const onFocus = () => void botsInFront(isTalking);
    const onBlur = () => void botsInFront(false);
    if (document.hasFocus()) onFocus();
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
    };
  }, [isTalking]);

  // A second Return would make another one.
  const makes = useRef(false);
  const make = useCallback(
    async (name: string, mark: number, task: string) => {
      if (makes.current) return;
      makes.current = true;
      const row = await makeBot(name, mark, task).finally(() => (makes.current = false));
      if (row === null) return;
      setNow((now) => ({ ...now, rows: withRow(now.rows, row) }));
      await open(row.id);
    },
    [open],
  );

  const rename = useCallback((id: string, name: string) => {
    if (name.trim() !== "") setNow((now) => withLook(now, id, { name }));
    void setUpBot(id, { name });
  }, []);

  const askMake = useCallback(async () => {
    const mine = ++turn.current;
    const mark = await freeMark();
    if (turn.current === mine) setAsks({ mark });
  }, []);
  const back = useCallback(() => askFor(null), [askFor]);
  // What it did can have changed that.
  const readAgain = useCallback((id: string) => {
    void readSetup(id, setups.current).then(
      (setup) => setAsks((asks) => withSetup(asks, id, () => setup)),
      () => {},
    );
  }, []);
  useDone(setup?.row, readAgain);
  const setUp = useCallback(async (id: string, changes: Changes) => {
    const row = await setUpBot(id, changes).catch(() => null);
    if (row === null) return false;
    setNow((now) => withLook(now, id, { name: row.name, mark: row.mark }));
    // Without a text, there is no file.
    const task = changes.task?.trim() === "" ? "" : changes.task;
    if (task !== undefined) setAsks((asks) => withSetup(asks, id, () => ({ task })));
    return true;
  }, []);

  const expand = useCallback((id: string, expanded: boolean) => {
    const changed = (row: Row) => (row.id === id ? { ...row, expanded } : row);
    setNow((now) => ({ ...now, rows: now.rows.map(changed) }));
    void expandBot(id, expanded);
  }, []);

  const { rows, open: opened } = now;
  const remove = useCallback(
    (id: string) => {
      const at = rows.findIndex((row) => row.id === id);
      const next = rows[at + 1] ?? rows[at - 1];
      // It takes a moment, and nothing can be done with the Bot from here on. Its row
      // comes again when it could not be deleted.
      setNow((now) => without(now, id));
      setAsks((asks) => (isOf(asks, id) ? null : asks));
      void deleteBot(id);
      if (opened !== null && botOf(opened) === id && next) void show(next.id);
    },
    [rows, opened, show],
  );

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

  const draft = useCallback((id: string, draft: Draft, took: number | null) => {
    setNow((now) => {
      const drafts = { ...now.drafts, [id]: draft };
      if (took === null) return { ...now, drafts };
      const returned = (now.returned[id] ?? []).filter(({ number }) => number !== took);
      const all = { ...now.took, [id]: Math.max(took, now.took[id] ?? 0) };
      return { ...now, drafts, returned: { ...now.returned, [id]: returned }, took: all };
    });
    void keepDraft(id, withoutLoading(draft), took !== null && took > 0 ? took : null);
  }, []);

  const choose = useCallback((item: string, asked: Asked) => {
    setNow((now) => ({ ...now, choosings: { ...now.choosings, [item]: asked } }));
    void keepChoosing(item, asked);
  }, []);

  const fill = useCallback((id: string, question: string, filled: Filled) => {
    setNow((now) => ({ ...now, filled: { ...now.filled, [question]: filled } }));
    void keepFilled(id, question, filled);
  }, []);

  // Each one that was not sent has a number of its own, below those of Rust.
  const refused = useRef(0);
  const say = useCallback(async (id: string, parts: Part[], answers: boolean) => {
    const said = await sayToBot(id, parts, answers).catch(() => false);
    // It goes back like what a Bot gives back, which Rust does not have.
    const back = {
      bot: id,
      type: "returned",
      value: { number: --refused.current, parts },
    } as const;
    if (!said) setNow((now) => after(now, back));
  }, []);

  return {
    ...now,
    lively,
    nextMark,
    making,
    setup,
    isTalking,
    onOpen: open,
    onExpand: expand,
    onAskMake: askMake,
    onAskSetup: askSetup,
    // To the conversation that was open.
    onBack: back,
    onSetUp: setUp,
    onPause: pauseSchedule,
    onDeleteSchedule: deleteSchedule,
    onMake: make,
    onRename: rename,
    onDelete: remove,
    onMore: more,
    onDraft: draft,
    onSay: say,
    onAnswer: answerBot,
    onChoosing: choose,
    onFill: fill,
    onOpenPage: openPageOfQuestion,
    onStop: stopBot,
    onNow: readQueueNow,
    onGoOn: goOnWithBot,
    onOpenFile: openSettingsOfBot,
    onTakeOut: takeOutOfQueue,
    onChoose: chooseForBot,
    onFind: commandsOfBot,
  };
}

function onlyWrites(news: News): boolean {
  return news.type === "changed" && news.value.every(({ type }) => type === "writes");
}

// In the order that the Bots were made in, which is the one of their IDs.
function withRow(rows: Row[], row: Row): Row[] {
  if (rows.some(({ id }) => id === row.id)) return rows.map((is) => (is.id === row.id ? row : is));
  return [...rows, row].sort((one, other) => (one.id < other.id ? -1 : 1));
}

// Tells of the Bot that is shown when it is done. It says nothing when another one is shown,
// or none, as when it was deleted.
function useDone(row: Row | undefined, tell: (id: string) => void) {
  const { id, atWork = false } = row ?? {};
  const worked = useRef<string | null>(null);
  useEffect(() => {
    if (id !== undefined && !atWork && worked.current === id) tell(id);
    worked.current = (atWork && id) || null;
  }, [id, atWork, tell]);
}

// `changes` gets what changes of that, by the IDs of the Bots.
async function readSetup(id: string, changes: Map<string, Partial<Setup>>): Promise<Setup> {
  changes.delete(id);
  const setup = await setupOfBot(id);
  // It can have changed while that was on its way.
  return { ...setup, ...changes.get(id) };
}

function withSetup(asks: Asks, id: string, change: (setup: Setup) => Partial<Setup>): Asks {
  return isOf(asks, id) ? { ...asks, ...change(asks) } : asks;
}

function isOf(asks: Asks, id: string): asks is { bot: string } & Setup {
  return asks !== null && "bot" in asks && asks.bot === id;
}

function withLook(now: BotsNow, id: string, look: Partial<Pick<Row, "name" | "mark">>): BotsNow {
  return { ...now, rows: now.rows.map((row) => (row.id === id ? { ...row, ...look } : row)) };
}

function without(now: BotsNow, bot: string): BotsNow {
  const rows = now.rows.filter(({ id }) => id !== bot);
  const isOpen = now.open !== null && botOf(now.open) === bot;
  return isOpen ? { ...now, rows, open: null, talk: null } : { ...now, rows };
}

function after(now: BotsNow, news: News): BotsNow {
  if (news.type === "row") return { ...now, rows: withRow(now.rows, news.value) };
  if (news.type === "gone") return without(now, news.bot);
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
