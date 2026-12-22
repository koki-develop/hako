import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";

import {
  changeSettings,
  openRepository,
  readSettings,
  type Settings as Values,
  settingsReady,
} from "./backend";

function Gear() {
  return (
    <svg className="category-icon" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="2.3" />
      <circle cx="8" cy="8" r="4.7" />
      <path d="M8 1.6v1.7M8 12.7v1.7M1.6 8h1.7M12.7 8h1.7M3.5 3.5l1.2 1.2M11.3 11.3l1.2 1.2M12.5 3.5l-1.2 1.2M4.7 11.3l-1.2 1.2" />
    </svg>
  );
}

function Settings() {
  const [values, setValues] = useState<Values | null>(null);
  const [version, setVersion] = useState("");

  useEffect(() => {
    void Promise.all([readSettings(), getVersion()]).then(([read, current]) => {
      setValues(read);
      setVersion(current);
    });
    const probe = [
      "AccentColor",
      "-apple-system-control-accent",
      "-apple-system-selected-content-background",
      "-apple-system-unemphasized-selected-content-background",
      "Canvas",
      "-apple-system-control-background",
    ].map((name) => {
      const el = document.createElement("i");
      el.style.setProperty("color", name);
      document.body.append(el);
      const seen = `${name}=${el.style.color === "" ? "unsupported" : getComputedStyle(el).color}`;
      el.remove();
      return seen;
    });
    console.error(probe.join(" | "));
    window.dispatchEvent(new ErrorEvent("error", { message: `PROBE ${probe.join(" | ")}` }));
  }, []);

  useEffect(() => {
    if (values) void settingsReady();
  }, [values]);

  useEffect(() => {
    const onFocus = () => document.documentElement.removeAttribute("data-inactive");
    const onBlur = () => document.documentElement.setAttribute("data-inactive", "");
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  if (!values) return null;
  const on = values.launchAtLogin;
  const toggle = async () => setValues(await changeSettings({ launchAtLogin: !on }));
  return (
    <div className="settings">
      <div className="sidebar">
        <div className="title-bar" data-tauri-drag-region />
        <nav aria-label="分類">
          <button type="button" className="category" aria-current="page">
            <Gear />
            一般
          </button>
        </nav>
        <footer>
          <span>Hako {version}</span>
          <a
            href="https://github.com/koki-develop/hako"
            onClick={(event) => {
              event.preventDefault();
              void openRepository();
            }}
          >
            GitHub
            <svg className="outward" viewBox="0 0 9 9" aria-hidden="true">
              <path d="M2 7l5-5M3 2h4v4" />
            </svg>
          </a>
        </footer>
      </div>
      <main>
        <h1 data-tauri-drag-region>一般</h1>
        <div className="group">
          <div className="row">
            <span id="launch-at-login">ログイン時に起動</span>
            <button
              type="button"
              role="switch"
              aria-checked={on}
              aria-labelledby="launch-at-login"
              className="switch"
              onClick={() => void toggle()}
            >
              <span />
            </button>
          </div>
        </div>
      </main>
    </div>
  );
}

export default Settings;
