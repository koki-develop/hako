import { type Ref, useState } from "react";

import type { Changes, Memory, Row } from "./backend";
import { BotForm } from "./BotForm";
import type { Box } from "./Composer";
import { keepKeyboard } from "./keyboard";
import { CrossMark } from "./marks";
import { Memories } from "./Memories";

type SetupProps = {
  ref: Ref<Box>;
  row: Row;
  // What the Bot is to do, as it was kept last.
  task: string;
  memories: Memory[];
  // Answers with whether the changes are kept.
  onSave: (changes: Changes) => Promise<boolean>;
  // The one in this file.
  onForget: (file: string) => void;
  onClose: () => void;
};

// Where the user sees and changes what a Bot is, in the place of a conversation.
export function Setup(props: SetupProps) {
  const { ref, row, task, memories, onSave, onForget, onClose } = props;
  // The rest can change elsewhere meanwhile, as the name does in the list.
  const [written, setWritten] = useState<Changes>({});
  const now: Required<Changes> = { name: row.name, mark: row.mark, task };
  const shown = { ...now, ...written };
  const changes = without(written, now);
  const write = (changes: Changes) =>
    setWritten((written) => without({ ...written, ...changes }, now));

  const save = async () => {
    if (await onSave(changes)) setWritten((written) => without(written, shown));
  };

  return (
    <div className="setup">
      <button
        type="button"
        className="close"
        aria-label="閉じる"
        onMouseDown={keepKeyboard}
        onClick={onClose}
      >
        <CrossMark />
      </button>
      <BotForm
        ref={ref}
        {...shown}
        onName={(name) => write({ name })}
        onMark={(mark) => write({ mark })}
        onTask={(task) => write({ task })}
        action="保存"
        isReady={Object.keys(changes).length > 0}
        onAct={() => void save()}
        onClose={onClose}
      />
      <Memories memories={memories} onForget={onForget} />
    </div>
  );
}

// What is another one than in `now`.
function without(changes: Changes, now: Required<Changes>): Changes {
  const isNew = ([key, value]: [string, unknown]) => value !== now[key as keyof Changes];
  return Object.fromEntries(Object.entries(changes).filter(isNew));
}
