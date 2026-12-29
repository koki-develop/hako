import type { MouseEvent } from "react";

import type { WorkerAsks } from "../backend";

type WorkerLinkProps = {
  worker: Pick<WorkerAsks, "worker" | "title"> & { onOpen: () => void };
  press: (act: () => void) => () => void;
};

// Goes to the conversation of the worker that asks.
export function WorkerLink({ worker, press }: WorkerLinkProps) {
  const onTitle = (event: MouseEvent) => {
    event.preventDefault();
    press(worker.onOpen)();
  };
  return (
    <a href={`#${worker.worker}`} draggable={false} onClick={onTitle}>
      {worker.title}
    </a>
  );
}
