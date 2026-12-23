import { useEffect, useState } from "react";

import { windowReady } from "../backend";
import { useSettings } from "../useSettings";
import { getVersion, openRepository } from "./backend";
import { categories } from "./categories";
import { useInFront } from "./useInFront";

// The window of the settings: the categories on the left, with the version of
// Hako under them, and the page of the one chosen on the right. Each of the
// two scrolls when it is longer than the window.
function Settings() {
  const { read, values, change, hotkeysChosen } = useSettings();
  const [category, setCategory] = useState(categories[0]);
  const [version, setVersion] = useState<string>();
  const [versionRead, setVersionRead] = useState(false);
  const inFront = useInFront();

  useEffect(() => {
    void getVersion()
      .then(setVersion, () => {})
      .then(() => setVersionRead(true));
  }, []);

  // The window is out of sight until then, so it never shows half filled.
  const ready = read && versionRead;
  useEffect(() => {
    if (ready) void windowReady();
  }, [ready]);

  const { Page } = category;
  return (
    <div className="settings" data-in-front={inFront}>
      <div className="sidebar">
        <div className="title-bar" data-tauri-drag-region />
        <nav className="categories" aria-label="設定の分類">
          {categories.map((listed) => (
            <button
              key={listed.key}
              type="button"
              className="category"
              aria-current={listed === category ? "page" : undefined}
              onClick={() => setCategory(listed)}
            >
              <svg className="category-icon" viewBox="0 0 16 16" aria-hidden="true">
                <path d={listed.icon} />
              </svg>
              {listed.name}
            </button>
          ))}
        </nav>
        <footer className="about">
          <span>{version ? `Hako ${version}` : "Hako"}</span>
          {/* Not a link: the window would go to the address itself, as by the menu of a link. */}
          <button type="button" className="repository" onClick={() => void openRepository()}>
            GitHub
            <svg className="outward" viewBox="0 0 9 9" aria-hidden="true">
              <path d="M2 7l5-5M3 2h4v4" />
            </svg>
          </button>
        </footer>
      </div>
      <main className="page">
        <h1 className="page-name" data-tauri-drag-region>
          {category.name}
        </h1>
        <div className="page-content">
          <Page values={values} change={change} hotkeysChosen={hotkeysChosen} />
        </div>
      </main>
    </div>
  );
}

export default Settings;
