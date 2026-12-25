import { useRef, useState } from "react";

import { type ExtensionToGo, leaveExtensionUninstall, uninstallExtension } from "../backend";
import { Question } from "./Question";

// Uninstalling an extension: Rust moves it to the Trash and turns the page back to the items
// once the user agrees, and this says so when it did not go.
export function UninstallExtension({ extension: { title, icon } }: { extension: ExtensionToGo }) {
  const [failed, setFailed] = useState(false);
  // So that a key pressed twice does it once.
  const wentOn = useRef(false);

  function goOn() {
    if (wentOn.current) return;
    wentOn.current = true;
    uninstallExtension().catch(() => setFailed(true));
  }

  return (
    <Question
      icon={icon}
      title={
        failed
          ? `「${title}」をアンインストールできませんでした`
          : `「${title}」をアンインストールしますか？`
      }
      failed={failed}
      about={failed ? "failed" : "asking"}
      go={{
        name: failed ? "閉じる" : "アンインストール",
        danger: !failed,
        isReady: true,
        isBusy: false,
        run: failed ? goBack : goOn,
      }}
      onBack={failed ? undefined : goBack}
      canCancel={!failed}
    />
  );
}

function goBack() {
  void leaveExtensionUninstall();
}
