import type { CategoryProps } from "./categories";
import { Group, HotkeyRow } from "./parts";

export default function Windows({ values, hotkeysChosen }: CategoryProps) {
  return (
    <Group heading="ホットキー">
      <HotkeyRow
        name="ウィンドウを切り替える"
        action="switcher"
        hotkeys={values?.hotkeys}
        onChosen={hotkeysChosen}
      />
    </Group>
  );
}
