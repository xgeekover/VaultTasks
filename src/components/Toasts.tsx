import { useStore } from "../store";
import { cx } from "./ui";

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const dismiss = useStore((s) => s.dismissToast);
  return (
    <div className="pointer-events-none absolute inset-x-0 bottom-3 z-50 flex flex-col items-center gap-1.5 px-3">
      {toasts.map((x) => (
        <button
          key={x.id}
          type="button"
          onClick={() => dismiss(x.id)}
          className={cx(
            "fade-in pointer-events-auto max-w-full rounded-lg px-3 py-1.5 text-left text-[0.82rem] shadow-lg",
            x.kind === "error" ? "bg-bad text-white" : "bg-popover text-fg ring-1 ring-line-strong",
          )}
        >
          {x.text}
        </button>
      ))}
    </div>
  );
}
