import { AwaitedKeys } from "./AwaitedKeys";
import { inWords } from "./hotkey";
import { Spoken } from "./Spoken";

type Props = {
  // What the hotkey reads as, or nothing without one.
  hotkey: string | null | undefined;
  // Whether the keys to become it are waited for.
  choosing?: boolean;
};

// The hotkey of something, wherever it stands as text.
export function HotkeyText({ hotkey, choosing }: Props) {
  if (choosing) return <AwaitedKeys />;
  if (!hotkey) return "なし";
  return <Spoken words={inWords(hotkey)}>{hotkey}</Spoken>;
}
