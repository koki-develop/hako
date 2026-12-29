import { expect, test } from "vitest";

import { short } from "./names";

test("cuts a name by what the eye sees as one character", () => {
  expect(short("a".repeat(40))).toBe("a".repeat(40));
  expect(short(`${"a".repeat(39)}が!`)).toBe(`${"a".repeat(39)}が`);
  expect(short("👨‍👩‍👧".repeat(50))).toBe("👨‍👩‍👧".repeat(40));
});
