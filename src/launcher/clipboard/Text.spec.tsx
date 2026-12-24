import { fireEvent, render } from "@testing-library/react";
import { expect, test } from "vitest";

import { PART_LINES } from "./parts";
import { Text } from "./Text";

// WebKit says so when it lays a part out, and when it no longer does.
function lay(part: Element, isLaidOut: boolean) {
  const event = Object.assign(new Event("contentvisibilityautostatechange"), {
    skipped: !isLaidOut,
  });
  fireEvent(part, event);
}

test("marks what was found further down once that is near the window", () => {
  const above = "line\n".repeat(PART_LINES);
  const start = above.length;
  const marks = [
    { start: 0, end: 4 },
    { start, end: start + 5 },
  ];

  const { container } = render(<Text text={`${above}found`} marks={marks} />);

  const [, below] = container.querySelectorAll(".part");
  const marked = () =>
    Array.from(container.querySelectorAll("mark"), ({ textContent }) => textContent);
  expect(below.textContent).toBe("found");
  expect(marked()).toEqual(["line"]);

  lay(below, true);
  expect(marked()).toEqual(["line", "found"]);

  lay(below, false);
  expect(marked()).toEqual(["line"]);
  expect(below.textContent).toBe("found");
});
