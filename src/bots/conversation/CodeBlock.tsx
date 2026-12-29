import { CopyButton } from "./CopyButton";

export function CodeBlock({ text, isRun = false }: { text: string; isRun?: boolean }) {
  return (
    <figure className="code">
      <pre>
        <code data-run={isRun || undefined}>{text}</code>
      </pre>
      <CopyButton text={text} label="コードをコピー" />
    </figure>
  );
}
