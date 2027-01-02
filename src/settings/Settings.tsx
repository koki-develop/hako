import { useEffect, useState } from "react";

import { windowReady } from "../shared/page/backend";
import { useSettings } from "../shared/page/useSettings";
import { PushButton, RowButton } from "../shared/ui/buttons";
import { getVersion, openRepository } from "./backend";
import { categories } from "./categories";
import { useUsesPointer } from "./useUsesPointer";

// The window of the settings: the categories on the left, with the version of
// Hako under them, and the page of the one chosen on the right. Each of the
// two scrolls when it is longer than the window.
function Settings() {
  const { read, ...settings } = useSettings();
  const [category, setCategory] = useState(categories[0]);
  const [version, setVersion] = useState<string>();
  const [versionRead, setVersionRead] = useState(false);
  const usesPointer = useUsesPointer();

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

  const hasAi = settings.values?.aiFeatures !== null;
  const shown = categories.filter(({ isOfAi }) => hasAi || !isOfAi);
  const { Page } = category;
  return (
    <div className="settings" data-uses-pointer={usesPointer}>
      <div className="sidebar">
        <div className="title-bar" data-tauri-drag-region />
        <nav className="categories" aria-label="設定の分類">
          {shown.map((listed) => (
            <RowButton
              key={listed.key}
              className="category"
              aria-current={listed === category ? "page" : undefined}
              onClick={() => setCategory(listed)}
            >
              <svg className="category-icon" viewBox="0 0 16 16" aria-hidden="true">
                <path d={listed.icon} />
              </svg>
              {listed.name}
            </RowButton>
          ))}
        </nav>
        <footer className="about">
          <span>{version ? `Hako ${version}` : "Hako"}</span>
          {/* Not an <a>: the window would go to the address itself. */}
          <PushButton className="link" onClick={() => void openRepository()}>
            GitHub
            <svg className="outward" viewBox="0 0 9 9" aria-hidden="true">
              <path d="M2 7l5-5M3 2h4v4" />
            </svg>
          </PushButton>
        </footer>
      </div>
      <Page name={category.name} {...settings} />
    </div>
  );
}

export default Settings;
