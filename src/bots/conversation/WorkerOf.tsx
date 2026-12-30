import { BotMark } from "../../shared/ui/BotMark";
import { PushButton } from "../../shared/ui/buttons";
import { named } from "../asking/asks";
import type { Row } from "../backend";
import { Chevron } from "../marks/marks";

type WorkerOfProps = { bot: Row; title: string; onBack: () => void };

// Says that the conversation below is with a worker, and goes back to its Bot.
export function WorkerOf({ bot, title, onBack }: WorkerOfProps) {
  return (
    <div className="worker-of">
      <PushButton aria-label={`${named(bot.name)}に戻る`} onClick={onBack}>
        <BotMark mark={bot.mark} small />
        <span>{bot.name}</span>
      </PushButton>
      <Chevron />
      <span className="title">{title}</span>
    </div>
  );
}
