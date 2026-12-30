import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { CrossButton } from "../shared/ui/CrossButton";

import "../shared/style/values.css";
import "../shared/style/pointer.css";
import "./style.css";

test("the pointer stays an arrow over a button of the launcher", () => {
  render(<CrossButton aria-label="ホットキーを解除" />);
  expect(getComputedStyle(screen.getByRole("button")).cursor).toBe("default");
});
