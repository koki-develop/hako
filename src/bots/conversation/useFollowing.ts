import {
  type RefObject,
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import type { Question } from "../backend";
import { useStill } from "../useStill";
import type { Talk } from "./talk";
import type { Coming } from "./useComing";

// How far from the bottom still counts as at the bottom, in pixels.
const NEAR = 4;
// How close to the top the user gets before the page asks for what is above it.
const ABOVE = 600;
// How long it takes to go down by most of what an answer grew, or back to the end, in
// milliseconds. A line of an answer is over before the next one comes.
const GLIDES = 110;
// How much shows above a question that is taller than the window, in pixels.
const OVER = 64;

// What there is below where the user reads, once they went up: only what they had come past, or
// something that was said since. None while they are at the end, or not far from it.
export type Below = "read" | "new" | null;

type FollowingProps = {
  talk: Talk;
  coming: Coming | null;
  toEnd: number;
  question: Question | null;
  // Has a frame for each thing that waits for an answer: of the Bot, and then of its workers.
  frames: RefObject<HTMLDivElement | null>;
  onNearTop: () => void;
  // How much of the bottom the box to write in covers.
  covered: number;
  // What was said so far (`saidIn`).
  said: Set<string>;
  onBelow: (below: Below) => void;
};

// Has the conversation go down with what comes, until the user goes up in it.
export function useFollowing({
  talk,
  coming,
  toEnd,
  question,
  frames,
  onNearTop,
  covered,
  said,
  onBelow,
}: FollowingProps) {
  const isStill = useStill();
  const view = useRef<HTMLDivElement>(null);
  const column = useRef<HTMLDivElement>(null);
  // Whether it goes down with what comes. Not while the user reads what is above.
  const follows = useRef(true);
  // Whether something was opened since, which stops it only until the bottom is in sight.
  const isOpened = useRef(false);
  // `rest` is how far there was to go down.
  const seen = useRef({ first: "", height: 0, top: 0, rest: 0 });
  // How much of what the answer grew by it still has to go down, so that its lines glide up.
  // All else that is below moves it at once.
  const behind = useRef(0);
  // Whether it goes back to the end by itself, as the user pressed the button for that or sent
  // something.
  const [returns, setReturns] = useState(false);
  const below = useRef<Below>(null);
  // What was said the last time it was drawn.
  const heard = useRef(said);

  const sent = talk.items.filter(({ what }) => what.type === "said").pop()?.id;
  const first = talk.items[0]?.id ?? "";
  const lastSent = useRef({ bot: talk.bot, sent, first });

  const own = question?.id;
  const workers = talk.asking.map(({ question }) => question.id);
  // Which workers waited when the Bot began to ask, and whether others came since. Those
  // come below what the user answers, without a move.
  const waited = useRef({ own, workers });
  const cameLater = useRef(false);
  useLayoutEffect(() => {
    if (waited.current.own !== own) waited.current = { own, workers };
    const isNew = (id: string) => !waited.current.workers.includes(id);
    cameLater.current = own !== undefined && workers.some(isNew);
  });

  // How far there is to go down: to the end, or to a question that would not show as it
  // goes further. Less than nothing where the user reads on below that.
  const restOf = useCallback(() => {
    const { scrollTop, scrollHeight, clientHeight } = view.current!;
    let to = scrollHeight - clientHeight;
    const all = frames.current?.children;
    if (all) {
      const [first, last] = [all[0], all[all.length - 1]] as HTMLElement[];
      if (cameLater.current) to -= bottomOf(last) - bottomOf(first);
      to = Math.min(to, (own === undefined ? last : first).offsetTop - OVER);
    }
    return to - scrollTop;
  }, [frames, own]);
  // Without how far it is pulled past its end, which it comes back from by itself.
  const topOf = useCallback(() => view.current!.scrollTop + Math.min(0, restOf()), [restOf]);
  // Whether the user went up since. Less than there was leaves it at the bottom.
  const wentUp = useCallback(
    () => view.current!.scrollTop < seen.current.top && restOf() > behind.current + 0.5,
    [restOf],
  );
  const goDown = useCallback(() => {
    const box = view.current!;
    const rest = restOf() - behind.current;
    if (rest > 0) box.scrollTop += rest;
    seen.current.top = topOf();
  }, [restOf, topOf]);

  // With half of what shows gone out of sight, the end is. A little further up, the user sees the
  // way back. It stays until they are at the end, and does not come and go halfway. Closing what
  // was opened can have the end in sight again, while it does not follow yet.
  const tell = useCallback(() => {
    const rest = restOf();
    if (follows.current || rest <= NEAR) below.current = null;
    else if (below.current === null && rest > (view.current!.clientHeight - covered) / 2) {
      below.current = "read";
    }
    onBelow(below.current);
  }, [restOf, covered, onBelow]);

  useLayoutEffect(() => {
    follows.current = true;
    behind.current = 0;
    seen.current.top = 0;
  }, [talk.bot, toEnd]);

  // Opening something stops it, though the bottom may be in sight all the same.
  useLayoutEffect(() => {
    if (seen.current.rest <= (isOpened.current ? NEAR : 0)) follows.current = true;
    if (follows.current) isOpened.current = false;
  }, [talk]);

  const grown = useRef<{ answer: number | null; height: number }>({ answer: null, height: 0 });
  const answer = coming?.answer ?? null;
  const arriving = coming?.ref;
  const isAsked = own !== undefined || workers.length > 0;
  useLayoutEffect(() => {
    const height = arriving?.current?.offsetHeight ?? 0;
    const before = grown.current;
    grown.current = { answer: height === 0 ? null : answer, height };
    // The first line takes the place of the one that said what the Bot does. A button to
    // answer with stays where it is, as the user may be about to press it.
    if (isStill || (!returns && (answer === null || isAsked))) behind.current = 0;
    else if (before.answer === answer) behind.current += Math.max(0, height - before.height);
  });
  const glide = useEffectEvent((passed: number) => {
    // The page can hear of that only after more came. As something changes it is no sign of
    // the user: WebKit can take what is new for empty at first, and goes up for that.
    if (wentUp()) follows.current = false;
    behind.current = follows.current ? behind.current * Math.exp(-passed / GLIDES) : 0;
    if (returns && behind.current < 0.5) {
      behind.current = 0;
      setReturns(false);
    }
    if (follows.current) goDown();
  });
  const isGliding = answer !== null || returns;
  useEffect(() => {
    if (!isGliding || isStill) return;
    let last = performance.now();
    const step = () => {
      const now = performance.now();
      glide(now - last);
      last = now;
      id = requestAnimationFrame(step);
    };
    let id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  }, [answer, isGliding, isStill]);

  // From far up, only the last window of it is gone through: more would be a blur.
  const glideToEnd = useCallback(() => {
    behind.current = isStill ? 0 : Math.min(restOf(), view.current!.clientHeight);
    setReturns(!isStill);
  }, [isStill, restOf]);

  // What was there goes up as far as what the user sent needs, and with it.
  useLayoutEffect(() => {
    const last = lastSent.current;
    lastSent.current = { bot: talk.bot, sent, first };
    // What was said before can come later.
    const isEarlier = last.first !== "" && first !== last.first;
    if (talk.bot !== last.bot || sent === last.sent || isEarlier) return;
    if (follows.current && !isAsked) glideToEnd();
  }, [talk.bot, sent, first, isAsked, glideToEnd]);

  // What was there stays where it is when something comes above it.
  useLayoutEffect(() => {
    const box = view.current!;
    if (follows.current) goDown();
    else if (first !== seen.current.first) {
      box.scrollTop += box.scrollHeight - seen.current.height;
    }
    // What comes above was said before.
    if (first === seen.current.first && [...said].some((one) => !heard.current.has(one))) {
      below.current = "new";
    }
    heard.current = said;
    tell();
    seen.current = { first, height: box.scrollHeight, top: topOf(), rest: restOf() };
    // Also when there is too little to scroll, as not everything is shown.
    if (box.scrollTop < ABOVE) onNearTop();
  });

  // The height also changes without a word from Rust: as the window or the box to write
  // in does, or a line of what goes on now comes and goes. It stops as the conversation
  // goes, and not a moment later, when there is nothing to measure.
  useLayoutEffect(() => {
    const box = view.current!;
    const observer = new ResizeObserver(() => {
      if (follows.current) goDown();
      Object.assign(seen.current, { height: box.scrollHeight, rest: restOf() });
      // An answer is higher in a narrower window, too, which is not that it grew.
      grown.current.height = arriving?.current?.offsetHeight ?? 0;
      tell();
    });
    observer.observe(box);
    observer.observe(column.current!);
    return () => observer.disconnect();
  }, [goDown, restOf, tell, arriving]);

  const onScroll = () => {
    const { scrollTop } = view.current!;
    const rest = restOf();
    // More can have come below since it went to the bottom, which is not the user.
    if (wentUp()) {
      follows.current = false;
      isOpened.current = false;
    } else if (rest <= (scrollTop > seen.current.top ? NEAR : 0)) follows.current = true;
    Object.assign(seen.current, { top: topOf(), rest });
    tell();
    if (scrollTop < ABOVE) onNearTop();
  };

  // What is opened stays where it is.
  const onOpened = useCallback(() => {
    follows.current = false;
    isOpened.current = true;
  }, []);

  const onToEnd = useCallback(() => {
    follows.current = true;
    glideToEnd();
    goDown();
    tell();
  }, [glideToEnd, goDown, tell]);

  return { view, column, onScroll, onOpened, onToEnd };
}

function bottomOf({ offsetTop, offsetHeight }: HTMLElement): number {
  return offsetTop + offsetHeight;
}
