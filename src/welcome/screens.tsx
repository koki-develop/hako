// The screens, in the order they show. A setting the user is to choose is a
// component here and one entry in the list, before the hotkey: pressing it ends
// the flow.

import { type ComponentType, useCallback, useRef } from "react";

import { Button, Buttons, Words } from "../parts";
import { useChoosing } from "../useChoosing";
import type { Settings } from "../useSettings";
import { Caps, EmptyCaps } from "./Caps";
import { keysOf } from "./keys";
import { useHeld } from "./useHeld";

type ScreenProps = Pick<Settings, "values" | "change" | "changed"> & {
  // Goes on to the next screen.
  next: () => void;
};

type Screen = {
  key: string;
  asksForHotkey: boolean;
  Page: ComponentType<ScreenProps>;
};

export const screens: readonly [Screen, ...Screen[]] = [
  { key: "hello", asksForHotkey: false, Page: Hello },
  { key: "login", asksForHotkey: false, Page: Login },
  { key: "hotkey", asksForHotkey: true, Page: Hotkey },
];

function Hello({ next }: ScreenProps) {
  return (
    <>
      <Words heading="Hako へようこそ">使う前に初期設定をします。</Words>
      <Buttons>
        <Button main onPress={next}>
          はじめる
        </Button>
      </Buttons>
    </>
  );
}

function Login({ change, next }: ScreenProps) {
  const answered = useRef(false);
  // Goes on once it is kept, and stays to be answered again when it is not.
  const answer = async (launchAtLogin: boolean) => {
    if (answered.current) return;
    answered.current = true;
    answered.current = await change({ launchAtLogin });
    if (answered.current) next();
  };
  return (
    <>
      <Words heading="ログイン時に自動で起動しますか？">あとから設定で変更できます。</Words>
      <Buttons>
        <Button main onPress={() => void answer(true)}>
          起動する
        </Button>
        <Button onPress={() => void answer(false)}>起動しない</Button>
      </Buttons>
    </>
  );
}

function Hotkey({ values, changed }: ScreenProps) {
  const onChosen = useCallback((launcherHotkey: string) => changed({ launcherHotkey }), [changed]);
  const { choosing, start, stop } = useChoosing("launcher", onChosen);
  if (choosing) return <ChooseHotkey stop={stop} />;
  // In one piece, as assistive technology reads each text apart.
  const line = `${values?.launcherHotkey} を押してください。`;
  return (
    <>
      <Words heading="ホットキーで Hako を開く">{line}</Words>
      {values && <Caps {...keysOf(values.launcherHotkey)} />}
      <Buttons>
        <Button onPress={start}>ホットキーを変更</Button>
      </Buttons>
    </>
  );
}

function ChooseHotkey({ stop }: { stop: () => void }) {
  const held = useHeld();
  return (
    <>
      <Words heading="ホットキーを変更">新しいキーの組み合わせを押してください。</Words>
      <EmptyCaps held={held} />
      <Buttons>
        <Button onPress={stop}>キャンセル</Button>
      </Buttons>
    </>
  );
}
