import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, Page } from "./parts";

export default function ClipboardHistory({ name, values, hotkeysChosen }: CategoryProps) {
  return (
    <Page name={name}>
      <Group heading="ホットキー">
        <HotkeyRow
          name="履歴を開く"
          action="clipboardHistory"
          hotkeys={values?.hotkeys}
          onChosen={hotkeysChosen}
        />
      </Group>
    </Page>
  );
}
