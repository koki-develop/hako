import { named } from "./asks";
import type { Row, WorkerRow } from "./backend";
import { keepKeyboard } from "./keyboard";
import { Chevron, RestMark, Spinner } from "./marks";

type FoldProps = { row: Row; onExpand: (expanded: boolean) => void };

// Shows the workers of a Bot, or hides them. It is beside the name, and in no button, so
// it is on the row of the Bot with the name once more, which nobody sees.
export function Fold({ row: { name, expanded }, onExpand }: FoldProps) {
  return (
    <span className="fold" data-name={name}>
      <button
        type="button"
        aria-label={`${named(name)}のワーカーを表示`}
        aria-expanded={expanded}
        onMouseDown={keepKeyboard}
        onClick={() => onExpand(!expanded)}
      >
        <Chevron />
      </button>
    </span>
  );
}

type WorkersProps = {
  name: string;
  workers: WorkerRow[];
  open: string | null;
  onOpen: (id: string) => void;
};

export function Workers({ name, workers, open, onOpen }: WorkersProps) {
  if (workers.length === 0) return <p className="no-workers">ワーカーはありません</p>;
  return (
    <ul className="workers" aria-label={`${named(name)}のワーカー`}>
      {workers.map(({ id, title, runs }) => (
        <li key={id}>
          <button
            type="button"
            className="worker"
            aria-current={id === open}
            onClick={() => onOpen(id)}
          >
            <span className="title">{title}</span>
            <span className="sign">
              <Runs runs={runs} />
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

// Whether something goes on, of a worker or of all that a Bot has.
export function Runs({ runs }: { runs: boolean }) {
  return runs ? <Spinner label="動作中" /> : <RestMark label="停止中" />;
}
