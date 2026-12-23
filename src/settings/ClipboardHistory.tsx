import type { CategoryProps } from "./categories";
import { Group, HotkeyRow } from "./parts";

export default function ClipboardHistory({ values, hotkeysChosen }: CategoryProps) {
  return (
    <Group heading="ホットキー">
      <HotkeyRow
        name="履歴を開く"
        action="clipboardHistory"
        hotkeys={values?.hotkeys}
        onChosen={hotkeysChosen}
      />
    </Group>
  );
}
