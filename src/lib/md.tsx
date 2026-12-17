import type { ReactNode } from "react";

/**
 * 할 일 본문의 가벼운 마크다운만 보여 준다: [[링크|별칭]], [텍스트](url), **굵게**, *기울임*,
 * `코드`, ~~취소~~, ==강조==, #태그. 오래된 macOS WebKit을 위해 lookbehind는 쓰지 않는다.
 */
const TOKEN =
  /(\[\[([^\]|]+)(?:\|([^\]]+))?\]\])|(\[([^\]]+)\]\(([^)\s]+)\))|(\*\*([^*]+)\*\*)|(__([^_]+)__)|(`([^`]+)`)|(~~([^~]+)~~)|(==([^=]+)==)|(\*([^*\s][^*]*)\*)|((^|\s)#([\p{L}\p{N}_\-/]+))/gu;

export function renderInline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of text.matchAll(TOKEN)) {
    const start = m.index ?? 0;
    if (start > last) out.push(text.slice(last, start));
    if (m[1]) {
      const target = m[2];
      const label = m[3] ?? target.split("#")[0].split("/").pop() ?? target;
      out.push(
        <span key={k++} className="text-accent">
          {label}
        </span>,
      );
    } else if (m[4]) {
      out.push(
        <span key={k++} className="text-accent underline decoration-dotted underline-offset-2" title={m[6]}>
          {m[5]}
        </span>,
      );
    } else if (m[7] || m[9]) {
      out.push(
        <strong key={k++} className="font-semibold">
          {m[8] ?? m[10]}
        </strong>,
      );
    } else if (m[11]) {
      out.push(
        <code key={k++} className="rounded bg-sunken px-1 text-[0.9em]">
          {m[12]}
        </code>,
      );
    } else if (m[13]) {
      out.push(
        <span key={k++} className="line-through opacity-70">
          {m[14]}
        </span>,
      );
    } else if (m[15]) {
      out.push(
        <mark key={k++} className="rounded bg-warn/25 px-0.5 text-inherit">
          {m[16]}
        </mark>,
      );
    } else if (m[17]) {
      out.push(<em key={k++}>{m[18]}</em>);
    } else if (m[19]) {
      if (m[20]) out.push(m[20]);
      out.push(
        <span key={k++} className="text-fg-3">
          #{m[21]}
        </span>,
      );
    }
    last = start + m[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/** 검색·툴팁용 평문 */
export function plainText(text: string): string {
  return text
    .replace(/\[\[([^\]|]+)\|([^\]]+)\]\]/g, "$2")
    .replace(/\[\[([^\]]+)\]\]/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/(\*\*|__|~~|==|`)/g, "");
}
