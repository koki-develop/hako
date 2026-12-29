import type { MouseEvent, ReactNode } from "react";

import { openLink } from "../backend";

// A link to a page. One that is not for a browser, such as the path of a file, goes nowhere.
export function Address({ href = "", children }: { href?: string; children?: ReactNode }) {
  if (!/^https?:\/\//i.test(href)) return children;
  const onClick = (event: MouseEvent) => {
    event.preventDefault();
    void openLink(href);
  };
  return (
    <a href={href} onClick={onClick} draggable={false}>
      {children}
    </a>
  );
}
