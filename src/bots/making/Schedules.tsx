import { type MouseEvent, useId, useState } from "react";
import { createPortal } from "react-dom";

import { Switch } from "../../shared/ui/Switch";
import type { Schedule } from "../backend";
import { Markdown } from "../conversation/Markdown";
import { Chevron } from "../marks/marks";
import { Menu } from "../Menu";

// How much room the menu needs at the pointer.
const MENU = { width: 158, height: 50 };

type SchedulesProps = {
  schedules: Schedule[];
  onPause: (id: string, paused: boolean) => void;
  onDelete: (id: string) => void;
  // Gives the keyboard back to what the user writes in.
  onLeave: () => void;
};

// What a Bot does at set times. The Bot makes and changes them, as the user asks it to. Here
// they see them, and stop them at once.
export function Schedules({ schedules, onPause, onDelete, onLeave }: SchedulesProps) {
  const [menu, setMenu] = useState<{
    id: string;
    byKey: boolean;
    left: number;
    top: number;
  } | null>(null);
  const heading = useId();
  const onMenu = (event: MouseEvent, id: string) => {
    event.preventDefault();
    setMenu({
      id,
      // As VoiceOver opens it.
      byKey: event.button !== 2 && !event.ctrlKey,
      left: Math.min(event.clientX, window.innerWidth - MENU.width),
      top: Math.min(event.clientY, window.innerHeight - MENU.height),
    });
  };
  const leave = () => {
    setMenu(null);
    onLeave();
  };

  return (
    <section className="notes" aria-labelledby={heading}>
      <div className="top">
        <h2 id={heading}>スケジュール</h2>
      </div>
      {/* Safari takes a list without marks for none. */}
      {/* oxlint-disable-next-line jsx-a11y/no-redundant-roles */}
      <ul role="list">
        {schedules.map((schedule) => (
          <OneSchedule
            key={schedule.id}
            schedule={schedule}
            isLit={schedule.id === menu?.id}
            onPause={(paused) => onPause(schedule.id, paused)}
            onMenu={(event) => onMenu(event, schedule.id)}
          />
        ))}
      </ul>
      {/* Always there, as assistive technology tells of what comes into one that is. */}
      <div role="status">{schedules.length === 0 && <p>スケジュールはありません</p>}</div>
      {menu &&
        createPortal(
          <Menu
            key={menu.id}
            label="スケジュール"
            rows={[{ name: "削除", danger: true }]}
            byKey={menu.byKey}
            place={{ left: menu.left, top: menu.top }}
            onClose={leave}
            onChoose={() => {
              onDelete(menu.id);
              leave();
            }}
          />,
          // What it is in can have places of its own to go by, in WebKit before Safari 18.4.
          document.body,
        )}
    </section>
  );
}

type OneScheduleProps = {
  schedule: Schedule;
  // While its menu is open.
  isLit: boolean;
  onPause: (paused: boolean) => void;
  onMenu: (event: MouseEvent) => void;
};

function OneSchedule({ schedule, isLit, onPause, onMenu }: OneScheduleProps) {
  const [isOpen, setIsOpen] = useState(false);
  const { name, when, prompt, paused } = schedule;
  return (
    <li className="schedule" data-paused={paused} data-menu={isLit}>
      <div onContextMenu={onMenu}>
        <button
          type="button"
          className="note"
          aria-expanded={isOpen}
          onClick={() => setIsOpen(!isOpen)}
        >
          <Chevron />
          <span>{name}</span> <time>{when}</time>
        </button>
        <Switch on={!paused} onChange={(on) => onPause(!on)} aria-label={name} />
      </div>
      {isOpen && (
        <div className="answer">
          <Markdown text={prompt} lines />
        </div>
      )}
    </li>
  );
}
