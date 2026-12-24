import { sentence } from "./asks";
import type { Row } from "./backend";
import { BotMark, Spinner } from "./marks";
import { plain } from "./markup";

function says({ asks, last }: Row): string {
  return asks ? sentence(asks) : plain(last ?? "");
}

type SidebarProps = { rows: Row[]; open: string | null; onOpen: (id: string) => void };

export function Sidebar({ rows, open, onOpen }: SidebarProps) {
  return (
    <aside data-tauri-drag-region>
      <ul className="bots" aria-label="Bot">
        {rows.map((row) => (
          <li key={row.id}>
            <button
              type="button"
              className="bot"
              data-unread={row.unread}
              aria-current={row.id === open}
              onClick={() => onOpen(row.id)}
            >
              <BotMark mark={row.mark} />
              <span className="words">
                <strong>{row.name}</strong>
                {says(row) && <small>{says(row)}</small>}
              </span>
              <span className="sign">
                {row.unread ? (
                  <i className="dot" role="img" aria-label="未読" />
                ) : (
                  row.atWork && <Spinner label="動作中" />
                )}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </aside>
  );
}
