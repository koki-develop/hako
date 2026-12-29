import { useRef, useState } from "react";

import type { Period } from "../shared/page/backend";
import { Question } from "../shared/ui/Question";
import { keepClipsFor } from "./backend";
import type { CategoryProps } from "./categories";
import { Group, HotkeyRow, Page, SelectRow } from "./parts";

const PERIODS: Record<Period, string> = {
  day: "1日",
  week: "1週間",
  month: "1か月",
  threeMonths: "3か月",
};

export default function ClipboardHistory(props: CategoryProps) {
  const { name, values, hotkeysChosen, readAgain } = props;
  const { choosing, tooOld, choose, answer } = usePeriod(readAgain);
  return (
    <Page name={name}>
      <Group>
        <SelectRow
          name="保存期間"
          description="期間を過ぎた履歴は自動で削除されます"
          options={PERIODS}
          value={choosing ?? values?.keepClipsFor}
          onChange={choose}
        />
      </Group>
      <Group heading="ホットキー">
        <HotkeyRow
          name="履歴を開く"
          action="clipboardHistory"
          hotkeys={values?.hotkeys}
          onChosen={hotkeysChosen}
        />
      </Group>
      {tooOld && (
        <Question
          fact={`${PERIODS[tooOld.period]}以上前の履歴が ${tooOld.count} 件あります`}
          question={`これらを削除して、保存期間を${PERIODS[tooOld.period]}に変更しますか？`}
          action="削除して変更"
          onAct={() => answer(true)}
          onCancel={() => answer(false)}
        />
      )}
    </Page>
  );
}

// Changes how long the history is kept. A period shows from when it is chosen, and
// no longer once Rust says that clips are too old for it: the user is asked first.
function usePeriod(onChanged: () => Promise<void>) {
  const [choosing, setChoosing] = useState<Period>();
  const [tooOld, setTooOld] = useState<{ period: Period; count: number }>();
  // Rust is asked for one after another, and not for one that another was chosen
  // after.
  const last = useRef<Period>(undefined);
  const before = useRef<Promise<void>>(undefined);

  async function change(period: Period, mayDelete: boolean) {
    if (period !== last.current) return;
    // Rust records its failures. The period is what it was then.
    const count = await keepClipsFor(period, mayDelete).catch(() => null);
    if (count === 0) await onChanged();
    if (period !== last.current) return;
    setChoosing(undefined);
    if (count) setTooOld({ period, count });
  }

  function ask(period: Period, mayDelete: boolean) {
    last.current = period;
    setChoosing(period);
    before.current = Promise.resolve(before.current).then(() => change(period, mayDelete));
  }

  return {
    choosing,
    tooOld,
    choose: (period: Period) => ask(period, false),
    answer: (deletes: boolean) => {
      setTooOld(undefined);
      if (deletes) ask(tooOld!.period, true);
    },
  };
}
