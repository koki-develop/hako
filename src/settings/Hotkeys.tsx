import type { Action } from "../backend";
import { useChoosing } from "../useChoosing";
import type { CategoryProps } from "./categories";
import { Group, HotkeyRow } from "./parts";

// The hotkeys, a group of rows for each part of Hako that has some.
export default function Hotkeys(settings: CategoryProps) {
  return (
    <Group>
      <ActionRow action="launcher" name="ランチャーを開く" {...settings} />
    </Group>
  );
}

type ActionRowProps = CategoryProps & { action: Action; name: string };

function ActionRow({ action, name, values, hotkeyChosen }: ActionRowProps) {
  const choosing = useChoosing(action, hotkeyChosen);
  return <HotkeyRow name={name} hotkey={values?.hotkeys[action]} choosing={choosing} />;
}
