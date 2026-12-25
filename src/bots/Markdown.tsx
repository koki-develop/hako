import { memo, type MouseEvent, type ReactNode } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkCjkFriendly from "remark-cjk-friendly/parseOnly";

import { openLink } from "./backend";
import { CodeBlock } from "./CodeBlock";
import { blocksOf, remarkGithub, remarkLines, remarkText } from "./markup";

// No HTML is ever made of the text: react-markdown makes elements of React, and shows the
// HTML in it as it is written.
const plugins = [remarkGithub, remarkCjkFriendly, remarkText];
const pluginsForLines = [...plugins, remarkLines];

const components: Components = {
  a: ({ href, children }) => <Address href={href}>{children}</Address>,
  // Nothing is fetched to show it.
  img: ({ src, alt }) => <Address href={typeof src === "string" ? src : ""}>{alt || src}</Address>,
  pre: ({ node }) => {
    const code = node?.children[0];
    const text = code?.type === "element" ? code.children[0] : undefined;
    return <CodeBlock text={text?.type === "text" ? text.value.replace(/\n$/, "") : ""} />;
  },
  ol: ({ start, children }) => (
    <ol start={start} style={{ counterReset: `number ${(start ?? 1) - 1}` }}>
      {children}
    </ol>
  ),
  table: ({ children }) => (
    <div className="table">
      <table>{children}</table>
    </div>
  ),
};

// One that is not for a browser, such as the path of a file, goes nowhere.
function Address({ href = "", children }: { href?: string; children?: ReactNode }) {
  if (!/^https?:\/\//i.test(href)) return children;
  const onClick = (event: MouseEvent) => {
    event.preventDefault();
    void openLink(href);
  };
  return (
    <a href={href} onClick={onClick} draggable={false}>
      {children}
    </a>
  );
}

const Block = memo(function Block({ text, lines }: { text: string; lines: boolean }) {
  return (
    <ReactMarkdown remarkPlugins={lines ? pluginsForLines : plugins} components={components}>
      {text}
    </ReactMarkdown>
  );
});

type MarkdownProps = {
  text: string;
  unfinished?: boolean;
  // Whether each line in it is on a line of its own, as it is in the file.
  lines?: boolean;
};

export function Markdown({ text, unfinished = false, lines = false }: MarkdownProps) {
  return blocksOf(text, unfinished).map((block, at) => (
    // They only grow at the end.
    // oxlint-disable-next-line react/no-array-index-key
    <Block key={at} text={block} lines={lines} />
  ));
}
