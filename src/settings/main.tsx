import React from "react";
import ReactDOM from "react-dom/client";

import { recordUncaught } from "../uncaught";
import Settings from "./Settings";

import "./style.css";

recordUncaught();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Settings />
  </React.StrictMode>,
);
