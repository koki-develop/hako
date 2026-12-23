import { type RefObject, useLayoutEffect } from "react";

// Points the input at the selected row, once the row is in the page. WebKit looks
// for the row as the attribute is written, and says nothing of one it does not
// find. In the JSX, React would write it before it adds the row.
export function usePointAt(input: RefObject<HTMLInputElement | null>, id: string | undefined) {
  useLayoutEffect(() => {
    if (id) input.current?.setAttribute("aria-activedescendant", id);
    else input.current?.removeAttribute("aria-activedescendant");
  }, [input, id]);
}
