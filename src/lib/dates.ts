/** 로컬 날짜 계산. 할 일 날짜는 "YYYY-MM-DD" 문자열로 다룬다(시간대 영향 없음). */

export function ymd(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function todayStr(now = new Date()): string {
  return ymd(now);
}

export function parseYmd(s: string): Date {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function addDays(s: string, n: number): string {
  const d = parseYmd(s);
  d.setDate(d.getDate() + n);
  return ymd(d);
}

/** b - a (일) */
export function diffDays(a: string, b: string): number {
  const ms = parseYmd(b).getTime() - parseYmd(a).getTime();
  return Math.round(ms / 86_400_000);
}

/** 다음 주 월요일 */
export function nextMonday(s: string): string {
  const d = parseYmd(s);
  const dow = d.getDay(); // 0=일
  const add = ((8 - dow) % 7) || 7;
  d.setDate(d.getDate() + add);
  return ymd(d);
}

/** 이번 주 일요일까지 남은 날 (일요일이면 0) */
export function daysToWeekEnd(s: string): number {
  const dow = parseYmd(s).getDay();
  return dow === 0 ? 0 : 7 - dow;
}

export function shortDate(s: string, lang: "ko" | "en"): string {
  const d = parseYmd(s);
  const thisYear = new Date().getFullYear();
  const opts: Intl.DateTimeFormatOptions = { month: "short", day: "numeric", weekday: "short" };
  if (d.getFullYear() !== thisYear) opts.year = "numeric";
  return d.toLocaleDateString(lang === "ko" ? "ko-KR" : "en-US", opts);
}

/** "HH:MM"을 화면용으로 (en은 12시간제) */
export function fmtTime(hm: string, lang: "ko" | "en"): string {
  if (lang === "ko") return hm;
  const [h, m] = hm.split(":").map(Number);
  const ap = h < 12 ? "AM" : "PM";
  const h12 = h % 12 === 0 ? 12 : h % 12;
  return `${h12}:${String(m).padStart(2, "0")} ${ap}`;
}

/** 마감 시각 (시간 없으면 그날 끝) */
export function dueMillis(due: string, time: string | null): number {
  const d = parseYmd(due);
  if (time) {
    const [h, m] = time.split(":").map(Number);
    d.setHours(h, m, 0, 0);
  } else {
    d.setHours(23, 59, 59, 999);
  }
  return d.getTime();
}
