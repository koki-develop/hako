// A probe, not part of the app: how long the launcher's list takes to show N
// candidates in a real WKWebView, built four ways.
import { useVirtualizer } from "@tanstack/react-virtual";
import { useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";

type Hit = { name: string; path: string };
type Results = { hits: Hit[]; selected: number };
type Variant = "all" | "all-cv" | "tanstack" | "own";

const ROW = 40;
const VIEW = 8 * ROW;
const OVERSCAN = 4;

declare global {
  interface Window {
    webkit?: { messageHandlers: { probe: { postMessage(message: string): void } } };
  }
}

function say(message: string) {
  if (window.webkit) window.webkit.messageHandlers.probe.postMessage(message);
  else console.log(message);
}

window.addEventListener("error", (event) => say(`ERROR ${event.message}`));
window.addEventListener("unhandledrejection", (event) => say(`ERROR ${String(event.reason)}`));

function Row({
  hit,
  selected,
  style,
}: {
  hit: Hit;
  selected: boolean;
  style?: React.CSSProperties;
}) {
  return (
    <li className="hit" role="option" aria-selected={selected} style={style}>
      {hit.name}
    </li>
  );
}

function AllList({ results, cv }: { results: Results; cv: boolean }) {
  const ref = useRef<HTMLUListElement>(null);
  useLayoutEffect(() => {
    ref.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [results]);
  return (
    <ul ref={ref} className={cv ? "hits cv" : "hits"} role="listbox">
      {results.hits.map((hit, index) => (
        <Row key={hit.path} hit={hit} selected={index === results.selected} />
      ))}
    </ul>
  );
}

function TanstackList({ results }: { results: Results }) {
  const ref = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: results.hits.length,
    getScrollElement: () => ref.current,
    estimateSize: () => ROW,
    overscan: OVERSCAN,
  });
  useLayoutEffect(() => {
    virtualizer.scrollToIndex(results.selected, { align: "auto" });
  }, [results, virtualizer]);
  return (
    <div ref={ref} className="hits">
      <ul
        role="listbox"
        style={{ height: virtualizer.getTotalSize(), position: "relative", margin: 0, padding: 0 }}
      >
        {virtualizer.getVirtualItems().map((item) => {
          const hit = results.hits[item.index];
          if (!hit) return null;
          return (
            <Row
              key={hit.path}
              hit={hit}
              selected={item.index === results.selected}
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                right: 0,
                transform: `translateY(${item.start}px)`,
              }}
            />
          );
        })}
      </ul>
    </div>
  );
}

function OwnList({ results }: { results: Results }) {
  const ref = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const count = results.hits.length;
  const first = Math.max(0, Math.floor(top / ROW) - OVERSCAN);
  const last = Math.min(count, Math.ceil((top + VIEW) / ROW) + OVERSCAN);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    const rowTop = results.selected * ROW;
    if (rowTop < element.scrollTop) element.scrollTop = rowTop;
    else if (rowTop + ROW > element.scrollTop + VIEW) element.scrollTop = rowTop + ROW - VIEW;
  }, [results]);
  return (
    <div ref={ref} className="hits" onScroll={(event) => setTop(event.currentTarget.scrollTop)}>
      <ul
        role="listbox"
        style={{
          boxSizing: "border-box",
          height: count * ROW,
          paddingTop: first * ROW,
          margin: 0,
          paddingLeft: 0,
        }}
      >
        {results.hits.slice(first, last).map((hit, index) => (
          <Row key={hit.path} hit={hit} selected={first + index === results.selected} />
        ))}
      </ul>
    </div>
  );
}

let show: (variant: Variant, results: Results) => void = () => {};

function Probe() {
  const [state, setState] = useState<{ variant: Variant; results: Results }>({
    variant: "all",
    results: { hits: [], selected: 0 },
  });
  show = (variant, results) => setState({ variant, results });
  const { variant, results } = state;
  if (results.hits.length === 0) return null;
  if (variant === "tanstack") return <TanstackList results={results} />;
  if (variant === "own") return <OwnList results={results} />;
  return <AllList results={results} cv={variant === "all-cv"} />;
}

function hits(count: number, step: number): Hit[] {
  const list: Hit[] = [];
  for (let i = 0; i < count; i += step) {
    list.push({ name: `アプリケーション ${i} Application`, path: `/Applications/App ${i}.app` });
  }
  return list;
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => {
      const channel = new MessageChannel();
      channel.port1.onmessage = () => resolve();
      channel.port2.postMessage(0);
    });
  });
}

function layout() {
  void document.body.offsetHeight;
  void document.querySelector(".hits")?.scrollHeight;
}

const round = (value: number) => Math.round(value * 100) / 100;

function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)] ?? 0;
}

async function measure(variant: Variant, count: number) {
  const a = hits(count, 1);
  // What typing one more letter leaves: two thirds of the candidates.
  const b = a.filter((_, index) => index % 3 !== 0);
  const reps = count >= 3000 ? 6 : 20;

  // From nothing to the list.
  flushSync(() => show(variant, { hits: [], selected: 0 }));
  await nextFrame();
  let start = performance.now();
  flushSync(() => show(variant, { hits: a, selected: 0 }));
  layout();
  const mount = performance.now() - start;
  await nextFrame();
  const nodes = document.querySelectorAll('[role="option"]').length;

  // Typing: the list is replaced by another.
  start = performance.now();
  for (let i = 0; i < reps; i++) {
    flushSync(() => show(variant, { hits: i % 2 === 0 ? b : a, selected: 0 }));
    layout();
  }
  const typing = (performance.now() - start) / reps;

  // The same, up to the next frame on screen.
  const frames: number[] = [];
  for (let i = 0; i < 6; i++) {
    const t = performance.now();
    flushSync(() => show(variant, { hits: i % 2 === 0 ? b : a, selected: 0 }));
    await nextFrame();
    frames.push(performance.now() - t);
  }

  // ctrl+n: the selection moves down one row, and the list follows it.
  const moves = Math.min(40, count - 1);
  start = performance.now();
  for (let i = 1; i <= moves; i++) {
    flushSync(() => show(variant, { hits: a, selected: i }));
    layout();
  }
  const move = (performance.now() - start) / moves;
  await nextFrame();
  const scroller = document.querySelector(".hits");
  const selected = document.querySelector('[aria-selected="true"]');
  const visible =
    scroller && selected
      ? selected.getBoundingClientRect().bottom <= scroller.getBoundingClientRect().bottom + 0.5 &&
        selected.getBoundingClientRect().top >= scroller.getBoundingClientRect().top - 0.5
      : false;

  // Jump to the last row.
  start = performance.now();
  flushSync(() => show(variant, { hits: a, selected: count - 1 }));
  layout();
  const jump = performance.now() - start;
  await nextFrame();
  await nextFrame();
  const last = document.querySelector('[aria-selected="true"]');
  const lastVisible =
    scroller && last
      ? last.getBoundingClientRect().bottom <= scroller.getBoundingClientRect().bottom + 0.5
      : false;

  return {
    variant,
    count,
    nodes,
    mount: round(mount),
    typing: round(typing),
    frame: round(median(frames)),
    move: round(move),
    jump: round(jump),
    selectedVisible: visible,
    lastVisible,
    scrollTop: scroller?.scrollTop,
  };
}

async function run() {
  say(
    `INFO ${JSON.stringify({
      userAgent: navigator.userAgent,
      contentVisibility: CSS.supports("content-visibility", "auto"),
      containIntrinsicSize: CSS.supports("contain-intrinsic-size", "auto 40px"),
      overscrollBehavior: CSS.supports("overscroll-behavior", "contain"),
      scrollbarWidth: CSS.supports("scrollbar-width", "none"),
      scrollend: "onscrollend" in window,
      devicePixelRatio: window.devicePixelRatio,
    })}`,
  );
  const root = document.getElementById("root");
  if (!root) throw new Error("no root");
  createRoot(root).render(<Probe />);
  await nextFrame();

  // Twice: the first round also warms the engine up.
  for (const round of [1, 2]) {
    for (const count of [100, 300, 1000, 3000, 10000]) {
      for (const variant of ["all", "all-cv", "tanstack", "own"] as const) {
        const result = await measure(variant, count);
        say(`RESULT ${JSON.stringify({ round, ...result })}`);
      }
    }
  }
  say("DONE");
}

void run();
