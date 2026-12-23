// The screens, in the order they show. A setting the user is to choose is a
// component here and one entry in the list, before the hotkey: pressing it ends
// the flow.

import { type ComponentType, useRef } from "react";

import { usedBy } from "../actions";
import { Button, Buttons, Words } from "../parts";
import { Permissions } from "../Permissions";
import { type Choosing, useChoosing } from "../useChoosing";
import { useHeld } from "../useHeld";
import { usePermissions } from "../usePermissions";
import type { Settings } from "../useSettings";
import { Caps, EmptyCaps } from "./Caps";
import { keysOf } from "./keys";

type ScreenProps = Pick<Settings, "values" | "change" | "hotkeysChosen"> & {
  // Goes on to the next screen.
  next: () => void;
};

type Screen = {
  key: string;
  asksForHotkey: boolean;
  Page: ComponentType<ScreenProps>;
};

const permissions: Screen = { key: "permissions", asksForHotkey: false, Page: Allow };

// How many there are is decided as the window opens, and does not change: the mark
// says how far the user is.
export function screensFor(lacksPermission: boolean): readonly [Screen, ...Screen[]] {
  return [
    { key: "hello", asksForHotkey: false, Page: Hello },
    { key: "login", asksForHotkey: false, Page: Login },
    ...(lacksPermission ? [permissions] : []),
    { key: "hotkey", asksForHotkey: true, Page: Hotkey },
  ];
}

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

const GO_ON = { given: "次へ", missing: "あとで" };

function Allow({ next }: ScreenProps) {
  const { read, shown, press } = usePermissions();
  // It takes a moment, and everything appears at once then.
  if (!read) return null;
  return <Permissions shown={shown} press={press} button={GO_ON} leave={next} />;
}

function Hotkey({ values, hotkeysChosen }: ScreenProps) {
  const choosing = useChoosing("launcher", hotkeysChosen);
  if (choosing.choosing) return <ChooseHotkey {...choosing} />;
  const hotkey = values?.hotkeys.launcher;
  // In one piece, as assistive technology reads each text apart.
  const line = `${hotkey} を押してください。`;
  return (
    <>
      <Words heading="ホットキーで Hako を開く">{line}</Words>
      {hotkey && <Caps {...keysOf(hotkey)} />}
      <Buttons>
        <Button onPress={choosing.start}>ホットキーを変更</Button>
      </Buttons>
    </>
  );
}

function ChooseHotkey({ inUse, stop, replace }: Choosing) {
  const held = useHeld();
  return (
    <>
      <Words heading="ホットキーを変更">
        新しいキーの組み合わせを押してください。
        {inUse && (
          <span className="in-use" role="alert">
            {usedBy(inUse).join("")}
          </span>
        )}
      </Words>
      <EmptyCaps held={held} />
      <Buttons>
        <Button onPress={stop}>キャンセル</Button>
        {inUse?.replaceable && <Button onPress={replace}>置き換える</Button>}
      </Buttons>
    </>
  );
}
