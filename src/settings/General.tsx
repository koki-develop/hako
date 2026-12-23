import { useCallback } from "react";

import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, SwitchRow } from "./parts";
import { useChoosing } from "./useChoosing";

export default function General({ values, change, changed }: CategoryProps) {
  const onChosen = useCallback((launcherHotkey: string) => changed({ launcherHotkey }), [changed]);
  const choosing = useChoosing("launcher", onChosen);
  return (
    <Group>
      <HotkeyRow name="ランチャーを開く" hotkey={values?.launcherHotkey} choosing={choosing} />
      <SwitchRow
        name="ログイン時に起動"
        on={values?.launchAtLogin}
        onChange={(launchAtLogin) => change({ launchAtLogin })}
      />
    </Group>
  );
}
