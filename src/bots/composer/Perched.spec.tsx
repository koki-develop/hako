import { render } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { Row } from "../backend";
import { makeLively } from "../marks/lively";
import { Perched } from "./Perched";

test("is moved only while it is up, as it stays in the page out of sight", () => {
  const lively = makeLively();
  const left = vi.fn();
  const perches = vi.spyOn(lively, "perches").mockReturnValue(left);
  const bot = { id: "a", mark: 0 } as Row;
  const drawn = (isUp: boolean) => <Perched bot={bot} isUp={isUp} lively={lively} />;
  const { rerender, container } = render(drawn(false));
  expect(perches).not.toHaveBeenCalled();
  rerender(drawn(true));
  expect(perches.mock.calls).toEqual([["a", container.querySelector("svg")]]);
  // Another picture of it is no reason to begin again.
  rerender(drawn(true));
  expect(perches).toHaveBeenCalledTimes(1);
  expect(left).not.toHaveBeenCalled();
  rerender(drawn(false));
  expect(left).toHaveBeenCalledTimes(1);
  expect(perches).toHaveBeenCalledTimes(1);
});
