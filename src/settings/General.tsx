import { useEffect, useState } from "react";

import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, SwitchRow } from "./parts";

// PROBE: the looks alone. Command+J stands for a key that cannot be used.
export default function General({ values, change }: CategoryProps) {
  const [recording, setRecording] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const [hotkey, setHotkey] = useState("⌥ Space");
  useEffect(() => {
    if (!recording) return;
    const pressed = (event: KeyboardEvent) => {
      if (["Meta", "Alt", "Control", "Shift"].includes(event.key)) return;
      event.preventDefault();
      setRecording(false);
      if (event.metaKey && event.code === "KeyJ") setRefused("⌘ Space");
      else if (event.code !== "Escape") setHotkey("⌃ ⌥ K");
    };
    addEventListener("keydown", pressed, true);
    return () => removeEventListener("keydown", pressed, true);
  }, [recording]);
  return (
    <Group>
      <HotkeyRow
        name="ランチャーを開く"
        hotkey={hotkey}
        recording={recording}
        refused={refused}
        onRecord={() => {
          setRefused(null);
          setRecording(true);
        }}
      />
      <SwitchRow
        name="ログイン時に起動"
        on={values?.launchAtLogin}
        onChange={(launchAtLogin) => change({ launchAtLogin })}
      />
    </Group>
  );
}
