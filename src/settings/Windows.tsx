import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, Page } from "./parts";

export default function Windows({ name, values, hotkeysChosen }: CategoryProps) {
  return (
    <Page name={name}>
      <Group heading="ホットキー">
        <HotkeyRow
          name="ウィンドウを切り替える"
          action="switcher"
          hotkeys={values?.hotkeys}
          onChosen={hotkeysChosen}
        />
      </Group>
    </Page>
  );
}
