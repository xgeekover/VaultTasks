import { ChevronDown, ChevronRight } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type { ThirdPartyNotices } from "../types";

export function Licenses() {
  const [data, setData] = useState<ThirdPartyNotices | null>(null);
  const [q, setQ] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    api.thirdPartyLicenses().then(setData).catch(() => setData({ generatedAt: "", packages: [], texts: [] }));
  }, []);
  const list = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return (data?.packages ?? []).filter((p) => !needle || `${p.name} ${p.license}`.toLowerCase().includes(needle));
  }, [data, q]);
  if (!data) return null;
  return (
    <div className="mt-2">
      <input className="field mb-1.5 w-full" placeholder={`${data.packages.length} packages`} value={q} onChange={(e) => setQ(e.target.value)} />
      <ul className="max-h-64 overflow-y-auto rounded-md border border-line text-[0.78rem] scroll">
        {list.map((p) => {
          const id = `${p.ecosystem}:${p.name}@${p.version}`;
          const isOpen = open === id;
          return (
            <li key={id} className="border-b border-line last:border-0">
              <button type="button" className="flex w-full items-center gap-1 px-2 py-1 text-left hover:bg-hover" onClick={() => setOpen(isOpen ? null : id)}>
                {isOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                <span className="min-w-0 flex-1 truncate">
                  {p.name} <span className="text-fg-3">{p.version}</span>
                </span>
                <span className="shrink-0 text-fg-3">{p.license}</span>
              </button>
              {isOpen && (
                <pre className="max-h-48 overflow-auto whitespace-pre-wrap bg-sunken px-2 py-1 text-[0.7rem] text-fg-2 scroll">
                  {p.text !== undefined ? data.texts[p.text] : p.license}
                </pre>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
