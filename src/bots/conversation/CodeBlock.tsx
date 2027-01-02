import { CopyButton } from "../../shared/ui/CopyButton";
import { copyText } from "../backend";

export function CodeBlock({ text, isRun = false }: { text: string; isRun?: boolean }) {
  return (
    <figure className="code">
      <pre>
        <code data-run={isRun || undefined}>{text}</code>
      </pre>
      <CopyButton copy={() => copyText(text)} label="コードをコピー" />
    </figure>
  );
}
