import { CopyButton } from "./CopyButton";

export function CodeBlock({ text }: { text: string }) {
  return (
    <figure className="code">
      <pre>
        <code>{text}</code>
      </pre>
      <CopyButton text={text} label="コードをコピー" />
    </figure>
  );
}
