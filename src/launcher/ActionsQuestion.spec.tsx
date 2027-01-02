import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { ActionsPlace } from "./ActionsPlace";
import { ActionsQuestion } from "./ActionsQuestion";
import { menuRows } from "./testing";

const press = (init: KeyboardEventInit) => fireEvent.keyDown(document.activeElement!, init);

function ask() {
  const on = { act: vi.fn(), cancel: vi.fn(), back: vi.fn(), close: vi.fn() };
  render(
    <ActionsPlace>
      <ActionsQuestion
        question="すべて削除しますか？"
        answers={[
          { name: "すべて削除", danger: true, run: on.act },
          { name: "キャンセル", run: on.cancel },
        ]}
        onBack={on.back}
        onClose={on.close}
      />
    </ActionsPlace>,
  );
  return on;
}

test("has the question and its answers, none of them selected, and nothing to type into", () => {
  ask();
  expect(screen.getByRole("menu", { name: "すべて削除しますか？" })).toBe(document.activeElement);
  expect(document.querySelector(".actions-question")?.textContent).toBe("すべて削除しますか？");
  expect(menuRows().map(({ textContent }) => textContent)).toEqual(["すべて削除", "キャンセル"]);
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("no key answers it before one of the arrows", () => {
  const { act, cancel, back, close } = ask();
  for (const key of [..."すべて削除delete", "Enter"]) press({ key });
  for (const on of [act, cancel, back, close]) expect(on).not.toHaveBeenCalled();

  press({ key: "ArrowDown" });
  press({ key: "Enter" });
  press({ key: "Enter", repeat: true });
  expect(act).toHaveBeenCalledTimes(1);
});

test("the up arrow selects the last answer first", () => {
  const { cancel } = ask();
  press({ key: "ArrowUp" });
  press({ key: "Enter" });
  expect(cancel).toHaveBeenCalledTimes(1);
});

test("Escape goes back, and Command+K closes it", () => {
  const { back, close } = ask();
  press({ key: "Escape" });
  expect(back).toHaveBeenCalledTimes(1);
  press({ key: "k", metaKey: true });
  expect(close).toHaveBeenCalledTimes(1);
});
