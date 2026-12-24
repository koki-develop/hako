import { AlertMark } from "./marks";

type TroubleProps = {
  error: string;
  // What Claude Code says of it.
  text: string;
};

// What went wrong. The others are yet to come.
export function Trouble({ error, text }: TroubleProps) {
  switch (error) {
    case "compaction_failed":
      return <Notice says="コンテキストを圧縮できませんでした。" why={text} />;
    case "usage_limit_reached":
      return <Notice says="Claude のプランの上限に達しました。" />;
    default:
      return null;
  }
}

function Notice({ says, why }: { says: string; why?: string }) {
  return (
    <div className="trouble">
      <AlertMark />
      <p>{says}</p>
      {why && <code>{why}</code>}
    </div>
  );
}
