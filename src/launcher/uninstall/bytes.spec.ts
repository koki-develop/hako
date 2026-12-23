import { expect, test } from "vitest";

import { bytes } from "./bytes";

test.each([
  [0, "0 バイト"],
  [999, "999 バイト"],
  [1000, "1 KB"],
  [12_288, "12 KB"],
  [999_499, "999 KB"],
  [999_500, "1 MB"],
  [2_140_000, "2.1 MB"],
  [96_040_000, "96 MB"],
  [511_400_000, "511 MB"],
  [999_600_000, "1 GB"],
  [1_420_000_000, "1.4 GB"],
  [3_000_000_000_000_000, "3000 TB"],
])("writes %i bytes as %s", (size, written) => {
  expect(bytes(size)).toBe(written);
});
