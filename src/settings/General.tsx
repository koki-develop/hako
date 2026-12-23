import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, SwitchRow } from "./parts";

export default function General({ values, change, hotkeysChosen }: CategoryProps) {
  return (
    <>
      <Group>
        <SwitchRow
          name="ログイン時に起動"
          on={values?.launchAtLogin}
          onChange={(launchAtLogin) => void change({ launchAtLogin })}
        />
      </Group>
      <Group heading="ホットキー">
        <HotkeyRow
          name="ランチャーを開く"
          action="launcher"
          required
          hotkeys={values?.hotkeys}
          onChosen={hotkeysChosen}
        />
      </Group>
    </>
  );
}
