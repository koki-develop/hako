import { expect, test } from "vitest";

import { ROOM, sizeOf } from "./size";

const image = (width: number, height: number) => ({ address: null, width, height });

test.each([
  ["a screenshot of a window", 1512, 982, 388, 252],
  ["a photo on its side", 3024, 4032, 189, 252],
  ["a small image, a pixel on each of the screen", 200, 100, 100, 50],
  ["one that is as thin as can be to fit", 1000, 3150, 80, 252],
])("fits %s in the room", (_, width, height, ...size) => {
  expect(sizeOf(image(width, height), 2)).toEqual({ width: size[0], height: size[1] });
});

test("fits a long page by its width, and is scrolled down", () => {
  expect(sizeOf(image(1200, 9000), 2)).toEqual({ width: ROOM.width, height: 2955 });
});

test("fits a long strip by its height, and is scrolled to the side", () => {
  expect(sizeOf(image(2400, 72), 2)).toEqual({ width: 1200, height: 36 });
  expect(sizeOf(image(9000, 1200), 2)).toEqual({ width: 1770, height: 236 });
});

test("leaves some of the room to the next of several images", () => {
  expect(sizeOf(image(1200, 900), 2, false)).toEqual({ width: 283, height: 212 });
  expect(sizeOf(image(1000, 2900), 2, false)).toEqual({ width: 73, height: 212 });
});

test("shows a thin image that is small as large as it is", () => {
  expect(sizeOf(image(300, 20), 2)).toEqual({ width: 150, height: 10 });
  expect(sizeOf(image(300, 20), 1)).toEqual({ width: 300, height: 20 });
});
