import { PushButton } from "../../shared/ui/buttons";
import { Menu } from "../../shared/ui/Menu";
import { useMenuButton } from "../../shared/ui/useMenuButton";
import type { Choice } from "../backend";
import { FoldMark } from "../marks/marks";
import type { Choices } from "./runs";

type ChoiceMenuProps = {
  // What is chosen here.
  label: string;
  choices: Choices;
  onChoose: (choice: Choice) => void;
  // Gives the keyboard to the box to write in.
  onLeave: () => void;
};

// A button that says what is on, with a menu above it to choose something else from.
export function ChoiceMenu({ label, choices, onChoose, onLeave }: ChoiceMenuProps) {
  const { open, close, button } = useMenuButton(onLeave);

  return (
    <div className="choice">
      <PushButton {...button} aria-label={`${label} ${choices.now}`}>
        <span>{choices.now}</span>
        <FoldMark />
      </PushButton>
      {open && (
        <Menu
          // What there is to choose can change meanwhile.
          key={choices.rows.map(({ name }) => name).join()}
          label={label}
          rows={choices.rows}
          byKey={open.byKey}
          onClose={close}
          onChoose={(at) => {
            close();
            // Also what is chosen already, as `/model` can have changed it since.
            onChoose(choices.rows[at].choice);
          }}
        />
      )}
    </div>
  );
}
