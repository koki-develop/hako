import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, SwitchRow } from "./parts";

export default function General({ values, change, hotkeyChosen }: CategoryProps) {
  return (
    <Group>
      <HotkeyRow
        name="ランチャーを開く"
        action="launcher"
        hotkeys={values?.hotkeys}
        onChosen={hotkeyChosen}
      />
      <SwitchRow
        name="ログイン時に起動"
        on={values?.launchAtLogin}
        onChange={(launchAtLogin) => void change({ launchAtLogin })}
      />
    </Group>
  );
}
