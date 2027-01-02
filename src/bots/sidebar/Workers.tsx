import type { RefCallback } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { RowButton } from "../../shared/ui/buttons";
import { Spinner } from "../../shared/ui/Spinner";
import type { Row, WorkerRow } from "../backend";
import { AskMark, Chevron, RestMark } from "../marks/marks";
import { named } from "../who";

type FoldProps = { row: Row; onExpand: (expanded: boolean) => void };

// Shows the workers of a Bot, or hides them. It is beside the name, and in no button, so
// it is on the row of the Bot with the name once more, which nobody sees.
export function Fold({ row: { name, expanded }, onExpand }: FoldProps) {
  return (
    <span className="fold" data-name={name}>
      <RowButton
        aria-label={`${named(name)}のワーカーを表示`}
        aria-expanded={expanded}
        onMouseDown={keepKeyboard}
        onClick={() => onExpand(!expanded)}
      >
        <Chevron />
      </RowButton>
    </span>
  );
}

type WorkersProps = {
  ref?: RefCallback<HTMLElement>;
  name: string;
  workers: WorkerRow[];
  open: string | null;
  onOpen: (id: string) => void;
};

export function Workers({ ref, name, workers, open, onOpen }: WorkersProps) {
  const rows = useComing(slide);
  if (workers.length === 0)
    return (
      <p ref={ref} className="no-workers">
        ワーカーはありません
      </p>
    );
  return (
    <ul ref={ref} className="workers" aria-label={`${named(name)}のワーカー`}>
      {workers.map((worker) => (
        <li key={worker.id} ref={rows}>
          <RowButton
            className="worker"
            aria-current={worker.id === open}
            onClick={() => onOpen(worker.id)}
          >
            <span className="title">{worker.title}</span>
            <span className="sign">
              <Does workers={[worker]} />
            </span>
          </RowButton>
        </li>
      ))}
    </ul>
  );
}

// What these do, a worker or all that a Bot has: first what the user has to do something about.
export function Does({ workers }: { workers: WorkerRow[] }) {
  if (workers.some(({ asks }) => asks)) return <Asks />;
  return workers.some(({ runs }) => runs) ? (
    <Spinner label="実行中" />
  ) : (
    <RestMark label="停止中" />
  );
}

// A Bot or a worker that goes on only once the user answered.
export function Asks() {
  return <AskMark label="返事待ち" />;
}
