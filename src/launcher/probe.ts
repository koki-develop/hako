import { invoke } from "@tauri-apps/api/core";

// PROBE, not for merge: waits as it is told, with nothing to do or without a rest.
const told = invoke<string>("probe_wait");

export async function probeWait() {
  const [kind, ms] = (await told).split(" ");
  if (kind === "idle") await new Promise((resolve) => setTimeout(resolve, Number(ms)));
  if (kind === "busy") {
    const end = performance.now() + Number(ms);
    while (performance.now() < end);
  }
}
