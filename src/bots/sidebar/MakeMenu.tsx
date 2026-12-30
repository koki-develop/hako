import { PushButton } from "../../shared/ui/buttons";
import { PlusMark } from "../marks/marks";
import { Menu } from "../Menu";
import { useMenuButton } from "../useMenuButton";

const LABEL = "作成";

type MakeMenuProps = {
  onMake: () => void;
  // Gives the keyboard to where the user writes.
  onLeave: () => void;
};

// The button over the Bots, with a menu below it that says what is made before the window
// turns to that.
export function MakeMenu({ onMake, onLeave }: MakeMenuProps) {
  const { open, close, button } = useMenuButton(onLeave);

  return (
    <div className="new">
      <PushButton {...button} aria-label={LABEL}>
        <PlusMark />
      </PushButton>
      {open && (
        <Menu
          label={LABEL}
          rows={[{ name: "Bot を作成…" }]}
          byKey={open.byKey}
          onClose={close}
          onChoose={() => {
            close();
            onMake();
          }}
        />
      )}
    </div>
  );
}
