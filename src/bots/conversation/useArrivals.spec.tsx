import { act, render, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import { expect, test } from "vitest";

import { moves } from "../../shared/motion/testing";
import { useArrivals } from "./useArrivals";

let setLines: (lines: string[]) => void;
function Page({ first }: { first: string[] }) {
  const column = useRef<HTMLDivElement>(null);
  const [lines, set] = useState(first);
  setLines = set;
  useArrivals(column, lines[0]);
  return (
    <div className="column" ref={column}>
      {lines.map((line) => (
        <div key={line} className={line}>
          <p>{line}</p>
        </div>
      ))}
    </div>
  );
}

const changes = (lines: string[]) => act(async () => setLines(lines));

test("what comes in a conversation comes in sight by degrees, and what was there does not", async () => {
  const page = moves();
  render(<Page first={["said"]} />);
  expect(page.all).toEqual([]);

  await changes(["said", "line"]);
  // In a page that is laid out nowhere, nothing is in sight.
  expect(page.all).toEqual([]);

  Element.prototype.getBoundingClientRect = () => DOMRect.fromRect({ y: 100, height: 20 });
  await changes(["said", "line", "trouble"]);
  expect(page.coming()).toEqual([screen.getByText("trouble").parentElement]);
});

test("an answer that is written piece by piece shows as it comes", async () => {
  const page = moves();
  Element.prototype.getBoundingClientRect = () => DOMRect.fromRect({ y: 100, height: 20 });
  render(<Page first={["said"]} />);
  await changes(["said", "answer arriving"]);
  expect(page.all).toEqual([]);
});

test("what was said before comes above the rest without a move", async () => {
  const page = moves();
  Element.prototype.getBoundingClientRect = () => DOMRect.fromRect({ y: 100, height: 20 });
  render(<Page first={["b"]} />);
  await changes(["a", "b"]);
  expect(page.all).toEqual([]);
  await changes(["a", "b", "c"]);
  expect(page.coming()).toHaveLength(1);
});
