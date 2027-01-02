import { BotMark } from "../../shared/ui/BotMark";
import { BOT_MARKS } from "../../shared/ui/botMarks";
import { PushButton } from "../../shared/ui/buttons";
import { Menu } from "../../shared/ui/Menu";
import { useMenuButton } from "../../shared/ui/useMenuButton";
import { FoldMark } from "../marks/marks";

const LABEL = "アイコン";

type MarkPickerProps = {
  // The number of the one that is on.
  mark: number;
  onMark: (mark: number) => void;
  // Gives the keyboard to where the user writes.
  onLeave: () => void;
};

// The mark of a Bot as a button, with all the marks below it to choose another from.
export function MarkPicker({ mark, onMark, onLeave }: MarkPickerProps) {
  const { open, close, button } = useMenuButton(onLeave);
  // One from before there were this many has a mark too.
  const now = mark % BOT_MARKS.length;

  return (
    <div className="marks">
      <PushButton {...button} aria-label={`${LABEL} ${BOT_MARKS[now].name}`}>
        <BotMark mark={now} />
        <FoldMark />
      </PushButton>
      {open && (
        <Menu
          label={LABEL}
          rows={BOT_MARKS.map(({ name }, at) => ({
            name,
            chosen: at === now,
            picture: <BotMark mark={at} />,
          }))}
          columns={6}
          byKey={open.byKey}
          onClose={close}
          onChoose={(at) => {
            close();
            onMark(at);
          }}
        />
      )}
    </div>
  );
}
