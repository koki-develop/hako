import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, Page, SwitchRow } from "./parts";

export default function General({ name, values, change, hotkeysChosen }: CategoryProps) {
  return (
    <Page name={name}>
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
    </Page>
  );
}
