import { Search, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { useStore } from "../store";

export function SearchBar() {
  const t = useStore((s) => s.t);
  const query = useStore((s) => s.query);
  const setQuery = useStore((s) => s.setQuery);
  const setSearching = useStore((s) => s.setSearching);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => ref.current?.focus(), []);
  return (
    <div className="fade-in mx-2 mb-1.5 flex items-center gap-1.5 rounded-md border border-line bg-sunken px-2">
      <Search size={14} className="text-fg-3" />
      <input
        ref={ref}
        className="h-7 min-w-0 flex-1 bg-transparent text-[0.88rem] outline-none placeholder:text-fg-3"
        placeholder={t("search.placeholder")}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && setSearching(false)}
      />
      <button type="button" aria-label={t("btn.close")} onClick={() => setSearching(false)} className="text-fg-3 hover:text-fg">
        <X size={14} />
      </button>
    </div>
  );
}
