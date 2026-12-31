import { act, render } from "@testing-library/react";
import { expect, test } from "vitest";

import { moves } from "../../shared/motion/testing";
import { NOTHING_OPEN, type Step } from "./past";
import { Steps } from "./Steps";

const step = (id: string) =>
  ({
    id,
    at: null,
    what: {
      type: "step",
      tool: { type: "run", command: id },
      end: { at: null, outcome: "done", created: false, added: 0, removed: 0, output: false },
    },
  }) as Step;
const nothing = () => {};
const drawn = (...ids: string[]) => (
  <Steps steps={ids.map(step)} opened={NOTHING_OPEN} onOpened={nothing} onOpen={nothing} />
);

test("what a Bot does first becomes a part of the line without a move, as nobody closed it", async () => {
  const page = moves();
  const { container, rerender } = render(drawn("a"));
  expect(container.querySelector("ul")).not.toBeNull();
  await act(async () => rerender(drawn("a", "b")));
  expect(container.querySelector("ul")).toBeNull();
  expect(page.all).toEqual([]);
});
