import { cx } from "../components/ui";

/** "9:5", "0930", "930" 같은 입력을 "HH:MM" 으로. 잘못되면 null. */
export function normalizeTime(raw: string): string | null {
  const s = raw.trim();
  if (!s) return null;
  let h: number;
  let m: number;
  const colon = /^(\d{1,2})[:.](\d{1,2})$/.exec(s);
  const digits = /^(\d{3,4})$/.exec(s);
  if (colon) {
    h = Number(colon[1]);
    m = Number(colon[2]);
  } else if (digits) {
    h = Number(digits[1].slice(0, -2));
    m = Number(digits[1].slice(-2));
  } else if (/^\d{1,2}$/.test(s)) {
    h = Number(s);
    m = 0;
  } else return null;
  if (h > 23 || m > 59) return null;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

/**
 * 시간 입력칸. 플랫폼마다 모양과 빈 값 표시가 다른 기본 time 입력 대신 "HH:MM" 글자로 받는다
 * (WebKitGTK 는 빈 칸에도 임의의 시각을 그려 오해를 산다).
 */
export function TimeInput({
  value,
  onChange,
  className,
  disabled,
  label,
}: {
  value: string;
  onChange: (v: string) => void;
  className?: string;
  disabled?: boolean;
  label: string;
}) {
  const bad = value.trim() !== "" && normalizeTime(value) === null;
  return (
    <input
      aria-label={label}
      inputMode="numeric"
      placeholder="--:--"
      maxLength={5}
      disabled={disabled}
      className={cx("field w-[4.2rem] text-center tabular-nums disabled:opacity-40", bad && "!border-bad", className)}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      onBlur={() => {
        const n = normalizeTime(value);
        if (n) onChange(n);
      }}
    />
  );
}
