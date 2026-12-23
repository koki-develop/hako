import type { CategoryProps } from "./categories";
import { Group, SwitchRow } from "./parts";

export default function General({ values, change }: CategoryProps) {
  return (
    <Group>
      <SwitchRow
        name="ログイン時に起動"
        on={values?.launchAtLogin}
        onChange={(launchAtLogin) => void change({ launchAtLogin })}
      />
    </Group>
  );
}
