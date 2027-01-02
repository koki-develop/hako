import { type ReactNode, useLayoutEffect, useRef } from "react";

import { actions as opens } from "../shared/motion/motion";

type Props = {
  // Whether what can be done is not known yet: only the input is there, out of sight.
  pending?: boolean;
  children: ReactNode;
};

// Where the actions are over a screen, for as long as they are open. It is as high as the whole
// list of them, and what is in it starts at its top, which therefore stays where it is while the
// list gets shorter and while a question or the choice of a hotkey takes its place. What is higher
// goes beyond it: below the launcher at its bottom, and over the list at its top.
export function ActionsPlace({ pending = false, children }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  // What is in it is laid out with every action first (Actions.tsx).
  useLayoutEffect(() => {
    if (pending) return;
    const place = ref.current!;
    place.style.minHeight = `${place.offsetHeight}px`;
    return opens(place);
  }, [pending]);

  return (
    <div ref={ref} className="actions-place" data-pending={pending ? "" : undefined}>
      {children}
    </div>
  );
}
