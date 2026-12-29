import { useState } from "react";

import { Question } from "../shared/ui/Question";
import { askForAi, showLogFile, turnAiOff } from "./backend";
import type { CategoryProps } from "./categories";
import { ButtonRow, Group, HotkeyRow, Page, SwitchRow } from "./parts";

export default function General(props: CategoryProps) {
  const { name, values, change, hotkeysChosen, readAgain } = props;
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
      {values?.aiFeatures !== null && <AiFeatures on={values?.aiFeatures} onOff={readAgain} />}
      <Group>
        <ButtonRow name="ログ" button="Finder に表示" onPress={() => void showLogFile()} />
      </Group>
    </Page>
  );
}

// They are turned on in a window of their own. The settings are read again once this one is
// in front after it, so the switch stays where it is until then.
function AiFeatures({ on, onOff }: { on: boolean | undefined; onOff: () => Promise<void> }) {
  // What is at work, while the user is asked about it.
  const [atWork, setAtWork] = useState<string | null>(null);

  // Rust records its failures. They stay on then.
  async function turnOff(mayStop: boolean) {
    const says = await turnAiOff(mayStop).catch(() => null);
    setAtWork(says);
    if (says === null) await onOff();
  }

  return (
    <Group>
      <SwitchRow
        name="AI 機能"
        description="Claude Code を使用します"
        on={on}
        onChange={(wanted) => void (wanted ? askForAi() : turnOff(false))}
      />
      {atWork !== null && (
        <Question
          fact={atWork}
          question="停止して AI 機能を無効にしますか？"
          action="停止して無効化"
          onAct={() => {
            setAtWork(null);
            void turnOff(true);
          }}
          onCancel={() => setAtWork(null)}
        />
      )}
    </Group>
  );
}
