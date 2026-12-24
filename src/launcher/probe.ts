// PROBE, not for merge: calls `then` after two frames, with when each came.
export function whenDrawn(then: (said: string) => void) {
  const start = performance.now();
  const at = () => `${Math.round(performance.now() - start)} ms`;
  const said = [`asked while ${document.visibilityState}`];
  const seen = () => said.push(`${document.visibilityState} after ${at()}`);
  document.addEventListener("visibilitychange", seen);
  requestAnimationFrame(() => {
    said.push(`first after ${at()}`);
    requestAnimationFrame(() => {
      said.push(`second after ${at()}`);
      document.removeEventListener("visibilitychange", seen);
      then(said.join(", "));
    });
  });
}
