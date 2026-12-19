import ReactMarkdown from "react-markdown";
import rehypeHighlight from "rehype-highlight";
import rehypeKatex from "rehype-katex";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import "katex/dist/katex.min.css";

interface MarkdownMessageProps {
  content: string;
}

/** Safe GFM + KaTeX + syntax-highlighted markdown renderer (raw HTML is never executed). */
export function MarkdownMessage({ content }: MarkdownMessageProps) {
  return (
    <div className="juno-prose text-[13.5px] leading-relaxed text-[var(--text-primary)] space-y-2.5 break-words">
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkMath]}
        rehypePlugins={[rehypeKatex, rehypeHighlight]}
        components={{
          pre: ({ children }) => (
            <pre className="surface-scroll overflow-x-auto rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 font-mono text-[12px]">
              {children}
            </pre>
          ),
          code: ({ className, children, ...props }) =>
            className ? (
              <code className={className} {...props}>
                {children}
              </code>
            ) : (
              <code
                className="rounded bg-[var(--bg-elevated)] px-1 py-0.5 font-mono text-[12px]"
                {...props}
              >
                {children}
              </code>
            ),
          table: ({ children }) => (
            <div className="overflow-x-auto rounded-lg border border-[var(--border-subtle)]">
              <table className="w-full text-left text-xs">{children}</table>
            </div>
          ),
          th: ({ children }) => (
            <th className="border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-3 py-1.5 font-medium text-[var(--text-secondary)]">
              {children}
            </th>
          ),
          td: ({ children }) => (
            <td className="border-t border-[var(--border-subtle)] px-3 py-1.5">{children}</td>
          ),
          a: ({ href, children }) => {
            const safe =
              href && (href.startsWith("https://") || href.startsWith("http://"))
                ? href
                : undefined;
            return (
              <a
                href={safe}
                target="_blank"
                rel="noopener noreferrer"
                className="underline underline-offset-4 text-[var(--accent-warm)]"
              >
                {children}
              </a>
            );
          },
        }}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
}
