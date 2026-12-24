import { mockIPC } from "@tauri-apps/api/mocks";
import { renderHook } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { useTaking } from "./useTaking";

let commands: string[];

beforeEach(() => {
  commands = [];
  mockIPC((command) => void commands.push(command));
});

// Something to take that is not over until it is told so.
function held() {
  let end = () => {};
  const over = new Promise<void>((resolve) => (end = resolve));
  return { ask: () => over, end: () => end() };
}

test("goes on with what is taken now when what was left before it is over", async () => {
  const { result } = renderHook(useTaking);
  const [before, now] = [held(), held()];
  const left = result.current.take(before.ask);
  result.current.stop();
  const taken = result.current.take(now.ask);

  before.end();
  expect(await left).toBe(false);
  // Nothing else is taken meanwhile.
  expect(await result.current.take(() => Promise.resolve())).toBe(false);

  now.end();
  expect(await taken).toBe(true);
  expect(await result.current.take(() => Promise.resolve())).toBe(true);
  expect(commands).toEqual(["stop_taking"]);
});

test("stops nothing once it is over", async () => {
  const { result } = renderHook(useTaking);
  await result.current.take(() => Promise.resolve());

  result.current.stop();

  expect(commands).toEqual([]);
});
