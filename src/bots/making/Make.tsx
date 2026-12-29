import { type Ref, useState } from "react";

import type { Box } from "../composer/Composer";
import { BotForm } from "./BotForm";

type MakeProps = {
  ref: Ref<Box>;
  // The mark it gets when the user chooses no other.
  mark: number;
  onMake: (name: string, mark: number, task: string) => void;
  // Nothing when there is no Bot to go back to.
  onCancel?: () => void;
};

// Where the user makes a Bot, in the place of a conversation.
export function Make({ ref, mark, onMake, onCancel }: MakeProps) {
  const [name, setName] = useState("");
  const [task, setTask] = useState("");
  const [chosen, setChosen] = useState<number | null>(null);
  const shown = chosen ?? mark;

  return (
    <BotForm
      ref={ref}
      name={name}
      mark={shown}
      task={task}
      onName={setName}
      onMark={setChosen}
      onTask={setTask}
      action="Bot を作成"
      isReady
      onAct={() => onMake(name, shown, task)}
      onClose={onCancel}
    />
  );
}
