import { type ReactNode, StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { ignoreRightClicks } from "./rightClick";
import { recordUncaught } from "./uncaught";

import "../style/motion.css";
import "../style/pointer.css";
import "../style/radius.css";
import "../style/values.css";

// Starts the page of a window, with what no page goes without.
export function start(page: ReactNode) {
  // Before the first render, so that a failure in it is recorded too.
  recordUncaught();
  ignoreRightClicks();
  createRoot(document.getElementById("root") as HTMLElement).render(
    <StrictMode>{page}</StrictMode>,
  );
}
