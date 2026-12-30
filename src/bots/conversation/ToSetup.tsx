import { keepKeyboard } from "../keyboard";
import { GearMark } from "../marks/marks";

// Shows what the Bot with this name is, from beside a line that is about that.
export function ToSetup({ name, onPress }: { name: string; onPress: () => void }) {
  return (
    <button
      type="button"
      className="to-setup"
      aria-label={`「${name}」の設定`}
      onMouseDown={keepKeyboard}
      onClick={onPress}
    >
      <GearMark />
    </button>
  );
}
