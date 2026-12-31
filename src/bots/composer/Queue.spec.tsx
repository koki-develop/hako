import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { expect, test } from "vitest";

import { moves } from "../../shared/motion/testing";
import type { Waiting } from "../backend";
import { Queue } from "./Queue";

const waits = (id: string): Waiting => ({ id, parts: [{ type: "text", value: id }] });
const nothing = () => {};

function Page() {
  const [queue, setQueue] = useState(["a", "b", "c", "d"].map(waits));
  const [selected, setSelected] = useState<string | null>("a");
  return (
    <Queue
      queue={queue}
      selected={selected}
      onSelect={setSelected}
      onLeave={nothing}
      onNow={nothing}
      onBack={nothing}
      onDrop={(id) => setQueue(queue.filter((one) => one.id !== id))}
    />
  );
}

test("one after another is taken out with a key, though each goes out of sight by degrees", async () => {
  const page = moves();
  Element.prototype.scrollIntoView = nothing;
  render(<Page />);
  const drop = () =>
    act(async () => {
      fireEvent.keyDown(document.activeElement!, { key: "Backspace" });
    });

  await drop();
  expect(document.activeElement?.textContent).toContain("b");
  await drop();
  await drop();
  expect(document.activeElement?.textContent).toContain("d");
  expect(screen.getAllByRole("listitem")).toHaveLength(1);
  expect(page.going()).toHaveLength(3);
});
