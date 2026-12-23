import type { Action } from "../backend";
import { useChoosing } from "../useChoosing";
import type { CategoryProps } from "./categories";
import { Group, HotkeyRow } from "./parts";

// The hotkeys, a group of rows for each part of Hako that has some.
export default function Hotkeys(settings: CategoryProps) {
  return (
    <Group>
      <ActionRow action="launcher" name="ランチャーを開く" required {...settings} />
    </Group>
  );
}

type ActionRowProps = CategoryProps & { action: Action; name: string; required?: boolean };

function ActionRow({ action, name, required, values, hotkeysChosen }: ActionRowProps) {
  const choosing = useChoosing(action, hotkeysChosen);
  return (
    <HotkeyRow
      name={name}
      hotkey={values?.hotkeys[action]}
      required={required}
      choosing={choosing}
    />
  );
}
