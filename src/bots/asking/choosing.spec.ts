import { expect, test } from "vitest";

import type { ChoiceQuestion } from "../backend";
import { answersOf, begin, choose, isDone, next, write } from "./choosing";

const choice = (several = false): ChoiceQuestion => ({
  question: "?",
  several,
  options: ["1", "2", "3"].map((label) => ({ label, description: null })),
});
const questions = [choice(), choice(true), choice()];
const [one, many] = questions;

test("goes on to what is not answered yet, until nothing is", () => {
  let now = choose({ ...begin(questions), page: 2 }, one, 0);
  expect(now.page).toBe(0);
  now = choose(now, one, 1);
  expect(now.page).toBe(1);
  // There may be more of these.
  now = choose(choose(now, many, 2), many, 0);
  expect([now.page, isDone(now)]).toEqual([1, true]);
  expect(answersOf(questions, now)).toEqual([["2"], ["1", "3"], ["1"]]);
  expect(isDone(choose(choose(now, many, 2), many, 0))).toBe(false);
  // Another choice then leads nowhere.
  expect(choose({ ...now, page: 0 }, one, 2).page).toBe(0);
});

test("takes other words in the place of an option, or along with several", () => {
  let now = write(choose(begin([one]), one, 0), one, "ほか");
  expect(answersOf([one], now)).toEqual([["ほか"]]);
  // They stay for when the user comes back to them.
  now = choose(now, one, 1);
  expect(answersOf([one], now)).toEqual([["2"]]);
  expect(now.chosen[0].written).toBe("ほか");
  expect(isDone(write(begin([one]), one, " "))).toBe(false);
  now = write(choose(begin([many]), many, 0), many, "ほか");
  expect(answersOf([many], now)).toEqual([["1", "ほか"]]);
  expect(next(now)).toBe(now);
});
