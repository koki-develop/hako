import { type RefCallback, useCallback, useLayoutEffect, useRef } from "react";

// The ref for what scrolls. It has `data-more` while there is more below what is in sight, so
// that its last line fades. `content` is what it holds.
export function useFade(content: string | undefined): RefCallback<HTMLElement> {
  const at = useRef<HTMLElement>(null);

  const look = useCallback(() => {
    const el = at.current;
    // A part of a pixel can be left at the end.
    if (el) el.dataset.more = String(el.scrollHeight - el.clientHeight - el.scrollTop > 1);
  }, []);
  useLayoutEffect(look, [look, content]);

  return useCallback(
    (el: HTMLElement | null) => {
      at.current = el;
      if (!el) return;
      const resized = new ResizeObserver(look);
      resized.observe(el);
      el.addEventListener("scroll", look, { passive: true });
      return () => {
        resized.disconnect();
        el.removeEventListener("scroll", look);
        at.current = null;
      };
    },
    [look],
  );
}
