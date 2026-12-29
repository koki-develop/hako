import {
  type RefObject,
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { selectionStep } from "../../shared/keys/keys";
import type { Command } from "../backend";
import type { Editor } from "./editor";
import type { Slash } from "./slash";

type Offered = {
  // What this was the answer to.
  slash: Slash;
  commands: Command[];
  selected: number;
};

type OffersProps = {
  editor: RefObject<Editor | null>;
  onFind: (typed: string, first: boolean) => Promise<Command[]>;
  // Another one each time that there is something else to find.
  offers: number;
  onSend: () => void;
};

// The ID of the row for a command, in the list with this ID.
export function rowOf(list: string, { name }: Command): string {
  return `${list}-${encodeURIComponent(name)}`;
}

// The commands and skills that show while the user writes one after a slash.
export function useOffers({ editor, onFind, offers, onSend }: OffersProps) {
  const [slash, setSlash] = useState<Slash | null>(null);
  const [offered, setOffered] = useState<Offered | null>(null);
  const [picked, setPicked] = useState<Command | null>(null);
  // What Return was pressed after before there was an answer.
  const held = useRef<Slash>(null);

  // What was there for the letters before stays until the answer comes.
  const isFor = (now: Slash) =>
    offered?.slash.from === now.from && offered.slash.first === now.first;
  const shown = slash && offered && isFor(slash) && offered.commands.length > 0 ? offered : null;

  const list = useId();
  const row = shown && rowOf(list, shown.commands[shown.selected]);
  // Once the row is in the page, which WebKit looks for at once.
  useLayoutEffect(() => {
    editor.current?.offer(row === null ? null : { list, row });
  }, [editor, list, row]);

  const pick = (command: Command) => {
    editor.current!.pick(command.name);
    // After that, which is something written too.
    setPicked(command);
  };
  const select = (selected: number) => setOffered((now) => now && { ...now, selected });

  const onSlash = (now: Slash | null) => {
    setSlash(now);
    if (now === null) setOffered(null);
  };

  const onWritten = () => setPicked(null);

  const onAnswer = useEffectEvent((commands: Command[]) => {
    // The same letters, with something else to find.
    const before = offered?.slash === slash ? offered?.commands[offered.selected]?.name : undefined;
    const selected = Math.max(
      commands.findIndex(({ name }) => name === before),
      0,
    );
    setOffered({ slash: slash!, commands, selected });
    if (held.current !== slash) return;
    held.current = null;
    if (commands.length > 0) pick(commands[selected]);
    else onSend();
  });
  const find = useEffectEvent(onFind);
  useEffect(() => {
    if (slash === null) return;
    let isOver = false;
    void find(slash.typed, slash.first).then((commands) => {
      if (!isOver) onAnswer(commands);
    });
    return () => {
      isOver = true;
    };
  }, [slash, offers]);

  const onKey = (event: KeyboardEvent, now: Slash) => {
    const hasNone = offered?.slash === now && offered.commands.length === 0;
    if (hasNone) return false;
    const with_ = event.shiftKey || event.metaKey || event.altKey || event.ctrlKey;
    if (event.key === "Escape") {
      if (!event.repeat) editor.current!.shut();
      return true;
    }
    if (event.key === "Enter" && !with_ && shown === null) {
      if (!event.repeat) held.current = now;
      return true;
    }
    if (shown === null) return false;
    if ((event.key === "Enter" || event.key === "Tab") && !with_) {
      if (!event.repeat) pick(shown.commands[shown.selected]);
      return true;
    }
    const step = selectionStep(event);
    if (step === 0) return false;
    select(Math.max(0, Math.min(shown.selected + step, shown.commands.length - 1)));
    return true;
  };

  return { list, shown, picked, pick, select, onSlash, onKey, onWritten };
}
