// TRIAL
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef } from "react";

import type { WholeClip } from "../backend";
import type { Listed } from "./clips";

export function useTrial(listed: Listed, read: WholeClip | undefined) {
  const since = useRef(0);
  const say = useRef((what: string) => {
    const from = since.current;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const ms = (performance.now() - from).toFixed(1);
        void invoke("record_page_error", { message: `TRIAL ${what}: ${ms} ms` });
      }),
    );
  });
  useEffect(() => say.current(`listed after a key, text of ${listed.query.length}`), [listed]);
  useEffect(() => say.current(`read after a key, ${read?.kind}`), [read]);
  useEffect(() => {
    let running = false;
    const run = () => {
      const began = performance.now();
      let before = began;
      const gaps: number[] = [];
      const tick = () => {
        const now = performance.now();
        gaps.push(now - before);
        before = now;
        if (now - since.current < 300) return requestAnimationFrame(tick);
        running = false;
        gaps.sort((a, b) => b - a);
        const most = gaps.slice(0, 5).map((gap) => gap.toFixed(0));
        void invoke("record_page_error", {
          message: `TRIAL frames after keys: ${gaps.length} in ${(now - began).toFixed(0)} ms, longest ${most.join(" ")}`,
        });
      };
      requestAnimationFrame(tick);
    };
    const stamp = () => {
      since.current = performance.now();
      if (!running) run();
      running = true;
    };
    const loadedOne = (event: Event) => {
      if (event.target instanceof HTMLImageElement && event.target.closest(".whole"))
        say.current("picture beside the list after a key");
    };
    document.addEventListener("keydown", stamp, true);
    document.addEventListener("load", loadedOne, true);
    return () => {
      document.removeEventListener("keydown", stamp, true);
      document.removeEventListener("load", loadedOne, true);
    };
  }, []);
}
