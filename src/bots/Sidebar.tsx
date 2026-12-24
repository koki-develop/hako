import { botOf, type Row } from "./backend";
import { BotMark, Spinner } from "./marks";
import { Fold, Runs, Workers } from "./Workers";

type SidebarProps = {
  rows: Row[];
  // The ID of a Bot or of a worker.
  open: string | null;
  onOpen: (id: string) => void;
  onExpand: (id: string, expanded: boolean) => void;
};

export function Sidebar({ rows, open, onOpen, onExpand }: SidebarProps) {
  return (
    <aside data-tauri-drag-region>
      <ul className="bots" aria-label="Bot">
        {rows.map((row) => (
          <li key={row.id}>
            <button
              type="button"
              className="bot"
              data-unread={row.unread}
              data-workers={row.workers.length > 0}
              aria-current={isIn(row, open)}
              onClick={() => onOpen(row.id)}
            >
              <BotMark mark={row.mark} />
              <span className="words">
                <strong>{row.name}</strong>
                {row.says && <small>{row.says}</small>}
              </span>
              <span className="sign">
                <Sign row={row} />
              </span>
            </button>
            {row.workers.length > 0 && (
              <Fold row={row} onExpand={(expanded) => onExpand(row.id, expanded)} />
            )}
            {row.expanded && row.workers.length > 0 && (
              <Workers name={row.name} workers={row.workers} open={open} onOpen={onOpen} />
            )}
          </li>
        ))}
      </ul>
    </aside>
  );
}

// Whether what is open is the Bot, or a worker that has no row of its own now.
function isIn({ id, workers, expanded }: Row, open: string | null): boolean {
  if (open === null || botOf(open) !== id) return false;
  return !(expanded && workers.some((worker) => worker.id === open));
}

function Sign({ row: { unread, atWork, workers, expanded } }: { row: Row }) {
  if (unread) return <i className="dot" role="img" aria-label="未読" />;
  if (atWork) return <Spinner label="動作中" />;
  // Of the ones that do not show.
  if (expanded || workers.length === 0) return null;
  return <Runs runs={workers.some(({ runs }) => runs)} />;
}
