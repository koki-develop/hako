import { expect, test } from "vitest";

import { day } from "./day";

test("says the day, and the year of another one", () => {
  const now = new Date(2026, 0, 1, 0, 5).getTime();
  expect(day(new Date(2026, 0, 1, 0, 0).getTime(), now)).toBe("1/1");
  expect(day(new Date(2025, 11, 31, 23, 59).getTime(), now)).toBe("2025/12/31");
});
