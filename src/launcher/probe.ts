// PROBE, not for merge: which way of saying that nothing is found Hako was started with.
import { invoke } from "@tauri-apps/api/core";

export const probe = { way: 0 };
void invoke<number>("probe_way").then((way) => (probe.way = way));

export function isOption(): boolean {
  return probe.way === 3 || probe.way === 4;
}
