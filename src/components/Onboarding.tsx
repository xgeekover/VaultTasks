import { FolderOpen, Vault } from "lucide-react";
import { useEffect, useState } from "react";
import { api, errText } from "../api";
import { useStore } from "../store";
import { Button } from "./ui";

export function Onboarding() {
  const t = useStore((s) => s.t);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);
  const [found, setFound] = useState<string[] | null>(null);

  useEffect(() => {
    api.detectVaults().then(setFound).catch(() => setFound([]));
  }, []);

  const use = (paths: string[]) => saveSettings({ vaults: paths }, true);
  const pick = async () => {
    try {
      const p = await api.pickFolder();
      if (p) await use([p]);
    } catch (e) {
      toast(t("toast.error", { e: errText(e) }), "error");
    }
  };

  return (
    <div className="scroll flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pb-4 pt-2">
      <div>
        <h2 className="text-[1.05rem] font-semibold">{t("onb.title")}</h2>
        <p className="mt-1 text-[0.85rem] leading-relaxed text-fg-2">{t("onb.body")}</p>
      </div>
      {found && found.length > 0 && (
        <div>
          <div className="mb-1 text-[0.75rem] font-semibold uppercase tracking-wide text-fg-3">{t("onb.found")}</div>
          <ul className="space-y-1">
            {found.map((p) => (
              <li key={p} className="flex items-center gap-2 rounded-md border border-line bg-sunken px-2 py-1.5">
                <Vault size={15} className="shrink-0 text-accent" />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[0.88rem] font-medium">{p.split(/[\\/]/).filter(Boolean).pop()}</div>
                  <div className="truncate text-[0.72rem] text-fg-3" title={p}>
                    {p}
                  </div>
                </div>
                <Button variant="primary" onClick={() => void use([p])}>
                  {t("onb.use")}
                </Button>
              </li>
            ))}
          </ul>
        </div>
      )}
      <Button onClick={() => void pick()} className="self-start">
        <FolderOpen size={14} />
        {t("onb.pick")}
      </Button>
    </div>
  );
}
