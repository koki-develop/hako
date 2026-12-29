import { BotMark } from "../../shared/ui/BotMark";
import { named } from "../asking/asks";
import type { Row } from "../backend";
import { Chevron } from "../marks/marks";

type WorkerOfProps = { bot: Row; title: string; onBack: () => void };

// Says that the conversation below is with a worker, and goes back to its Bot.
export function WorkerOf({ bot, title, onBack }: WorkerOfProps) {
  return (
    <div className="worker-of">
      <button type="button" aria-label={`${named(bot.name)}に戻る`} onClick={onBack}>
        <BotMark mark={bot.mark} small />
        <span>{bot.name}</span>
      </button>
      <Chevron />
      <span className="title">{title}</span>
    </div>
  );
}
