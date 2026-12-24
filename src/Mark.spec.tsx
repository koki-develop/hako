import { render } from "@testing-library/react";
import { expect, test } from "vitest";

import { Mark } from "./Mark";

import "./screen.css";

test.each([2, 3, 5])("the square grows by as much with each of %i screens", (all) => {
  const { container, rerender } = render(<Mark done={0} all={all} />);
  const square = () => container.querySelector<HTMLElement>(".square");
  expect(square()).toBeNull();
  for (let done = 1; done <= all; done++) {
    rerender(<Mark done={done} all={all} />);
    const { style } = square()!;
    expect(Number(style.getPropertyValue("--from"))).toBeCloseTo((done - 1) / all);
    expect(Number(style.getPropertyValue("--to"))).toBeCloseTo(done / all);
    expect(container.querySelector(".check") !== null).toBe(done === all);
  }
  for (let done = all - 1; done >= 0; done--) {
    rerender(<Mark done={done} all={all} />);
    const { style } = square()!;
    expect(Number(style.getPropertyValue("--from"))).toBeCloseTo((done + 1) / all);
    expect(Number(style.getPropertyValue("--to"))).toBeCloseTo(done / all);
    expect(container.querySelector(".check")).toBeNull();
  }
});

test("the square turns the other way as the user goes back", () => {
  const { container, rerender } = render(<Mark done={1} all={3} />);
  // Where the square turns from, which screen.css sets as the user goes back
  // and leaves to the keyframes otherwise.
  const turn = () =>
    getComputedStyle(container.querySelector(".square")!).getPropertyValue("--turn");
  expect(turn()).toBe("");
  rerender(<Mark done={0} all={3} />);
  expect(turn()).toBe("270deg");
  rerender(<Mark done={1} all={3} />);
  expect(turn()).toBe("");
});
