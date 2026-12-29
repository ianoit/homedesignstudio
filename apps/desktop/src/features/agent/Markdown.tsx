/** The little formatting Claude uses in short replies: paragraphs, lists, bold, italic and code. */
import { Fragment, type ReactNode } from 'react';

const INLINE = /(\*\*[^*]+\*\*|`[^`]+`|\*[^*\s][^*]*\*)/;

function inline(text: string): ReactNode[] {
  return text.split(INLINE).map((part, i) => {
    if (i % 2 === 0) return part;
    if (part.startsWith('**')) return <strong key={i}>{part.slice(2, -2)}</strong>;
    if (part.startsWith('`')) return <code key={i}>{part.slice(1, -1)}</code>;
    return <em key={i}>{part.slice(1, -1)}</em>;
  });
}

const BULLET = /^\s*[-*•]\s+(.*)$/;
const NUMBER = /^\s*(\d+)[.)]\s+(.*)$/;
const HEADING = /^#{1,6}\s+(.*)$/;

export function Markdown({ text }: { text: string }) {
  const out: ReactNode[] = [];
  const lines = text.split('\n');
  for (let i = 0; i < lines.length;) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
      continue;
    }
    const rule = BULLET.test(line) ? BULLET : NUMBER.test(line) ? NUMBER : null;
    if (rule) {
      const start = i;
      const items: ReactNode[] = [];
      for (let m; i < lines.length && (m = rule.exec(lines[i])); i++) items.push(<li key={i}>{inline(m[m.length - 1])}</li>);
      const first = Number(NUMBER.exec(lines[start])?.[1] ?? 1);
      out.push(rule === BULLET ? <ul key={start}>{items}</ul> : <ol key={start} start={first}>{items}</ol>);
      continue;
    }
    const heading = HEADING.exec(line);
    if (heading) {
      out.push(<p key={i}><strong>{inline(heading[1])}</strong></p>);
      i++;
      continue;
    }
    const start = i;
    const para: string[] = [];
    while (i < lines.length && lines[i].trim() && !BULLET.test(lines[i]) && !NUMBER.test(lines[i]) && !HEADING.test(lines[i])) para.push(lines[i++]);
    out.push(<p key={start}>{para.map((l, n) => <Fragment key={n}>{n > 0 && <br />}{inline(l)}</Fragment>)}</p>);
  }
  return <div className="agent-text">{out}</div>;
}
