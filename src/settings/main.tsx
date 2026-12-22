import React from "react";
import ReactDOM from "react-dom/client";

import { recordUncaught } from "../uncaught";
import Settings from "./Settings";

import "./style.css";

// Before the first render, so that a failure in it is recorded too.
recordUncaught();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Settings />
  </React.StrictMode>,
);
