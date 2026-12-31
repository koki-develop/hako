// The screens, in the order they show. A setting the user is to choose is a
// component here and one entry in the list, before the hotkey: pressing it ends
// the flow.

import { type ComponentType, useRef } from "react";

import { pressInWords } from "../shared/keys/actions";
import { keysOf } from "../shared/keys/hotkey";
import { Spoken } from "../shared/keys/Spoken";
import { type Choosing, useChoosing } from "../shared/keys/useChoosing";
import { UsedBy } from "../shared/keys/UsedBy";
import { useHeld } from "../shared/keys/useHeld";
import { fold } from "../shared/motion/motion";
import { useComing } from "../shared/motion/useComing";
import type { PermissionsNow } from "../shared/page/usePermissions";
import type { Settings } from "../shared/page/useSettings";
import { PushButton } from "../shared/ui/buttons";
import { Button, Buttons, Words } from "../shared/ui/parts";
import { Permissions } from "../shared/ui/Permissions";
import { Caps, EmptyCaps } from "./Caps";

type ScreenProps = Pick<Settings, "values" | "change" | "hotkeysChosen"> & {
  permissions: PermissionsNow;
  // Whether the user has said if Hako starts at login, which only they know: the
  // setting reads the same before.
  answered: boolean;
  onAnswered: () => void;
  // Goes on to the next screen, or back to the one before. Neither does anything
  // once the user has left the screen that was given it.
  next: () => void;
  back: () => void;
};

export type ScreenKey = "hello" | "login" | "permissions" | "hotkey";

type Screen = {
  key: ScreenKey;
  asksForHotkey: boolean;
  Page: ComponentType<ScreenProps>;
};

const permissions: Screen = { key: "permissions", asksForHotkey: false, Page: Allow };

// How many there are is decided as the window opens, and does not change: the bar
// and the mark say how far the user is.
export function screensFor(lacksPermission: boolean): readonly Screen[] {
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
      <Words heading="Hako へようこそ">最初にいくつか設定します。</Words>
      <Buttons>
        <Button main onPress={next}>
          はじめる
        </Button>
      </Buttons>
    </>
  );
}

function Back({ onPress }: { onPress: () => void }) {
  return (
    <PushButton
      className="back"
      aria-label="戻る"
      // The second click of a double click is for the screen before, whose button
      // is in the same place.
      onClick={(event) => {
        if (event.detail < 2) onPress();
      }}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path d="M10 3L5 8l5 5" />
      </svg>
    </PushButton>
  );
}

function Login({ values, change, answered, onAnswered, next, back }: ScreenProps) {
  const waiting = useRef(false);
  // What the setting is now, which the user can have changed elsewhere since.
  const chosen = answered ? values?.launchAtLogin : undefined;
  // Goes on once it is kept, and stays to be answered again when it is not.
  const answer = async (launchAtLogin: boolean) => {
    if (waiting.current) return;
    if (launchAtLogin === chosen) {
      next();
      return;
    }
    waiting.current = true;
    const kept = await change({ launchAtLogin });
    waiting.current = false;
    if (!kept) return;
    onAnswered();
    next();
  };
  return (
    <>
      <Back onPress={back} />
      <Words heading="ログイン時に自動で起動しますか？">あとから設定で変更できます。</Words>
      <Buttons>
        <Button main={chosen !== false} chosen={chosen} onPress={() => void answer(true)}>
          起動する
        </Button>
        <Button
          main={chosen === false}
          chosen={chosen === false}
          onPress={() => void answer(false)}
        >
          起動しない
        </Button>
      </Buttons>
    </>
  );
}

const GO_ON = { given: "次へ", missing: "あとで" };

function Allow({ permissions: { shown, press }, next, back }: ScreenProps) {
  return (
    <>
      <Back onPress={back} />
      <Permissions shown={shown} press={press} button={GO_ON} leave={next} />
    </>
  );
}

function Hotkey({ values, hotkeysChosen, back }: ScreenProps) {
  const choosing = useChoosing("launcher", hotkeysChosen);
  if (choosing.choosing) return <ChooseHotkey {...choosing} />;
  const hotkey = values?.hotkeys.launcher;
  return (
    <>
      <Back onPress={back} />
      <Words heading="ホットキーで Hako を開く">
        {hotkey && <Spoken words={pressInWords(hotkey)}>{hotkey} を押してください。</Spoken>}
      </Words>
      {hotkey && <Caps {...keysOf(hotkey)} />}
      <Buttons>
        <Button onPress={choosing.start}>ホットキーを変更</Button>
      </Buttons>
    </>
  );
}

function ChooseHotkey({ inUse, stop, replace }: Choosing) {
  const folds = useComing(fold);
  const held = useHeld();
  return (
    <>
      <Words heading="ホットキーを変更">
        新しいキーの組み合わせを押してください。
        {inUse && (
          <span ref={folds} className="in-use" role="alert">
            <UsedBy inUse={inUse} />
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
