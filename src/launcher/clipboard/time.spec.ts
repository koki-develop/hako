import { expect, test } from "vitest";

import { copiedAt } from "./time";

const at = (...date: [number, number, number, number, number]) => new Date(...date).getTime();
const now = at(2027, 0, 1, 9, 5);

test("says the time alone for what was copied today", () => {
  expect(copiedAt(at(2027, 0, 1, 0, 0), now)).toBe("0:00");
  expect(copiedAt(at(2027, 0, 1, 9, 5), now)).toBe("9:05");
});

test("says yesterday, also when that was last year", () => {
  expect(copiedAt(at(2026, 11, 31, 23, 59), now)).toBe("昨日 23:59");
});

test("says the day for what was copied before", () => {
  expect(copiedAt(at(2026, 11, 30, 21, 14), now)).toBe("12月30日 21:14");
});
