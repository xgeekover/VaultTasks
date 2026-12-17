import { getCurrentWindow } from "@tauri-apps/api/window";

type Dir = "East" | "West" | "South" | "SouthEast" | "SouthWest" | "North" | "NorthEast" | "NorthWest";

/** 데코레이션 없는 창의 가장자리 크기 조절 손잡이 */
export function ResizeHandles({ vertical }: { vertical: boolean }) {
  const start = (dir: Dir) => (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    void getCurrentWindow().startResizeDragging(dir);
  };
  const base = "absolute z-40";
  return (
    <>
      <div className={`${base} inset-y-3 left-0 w-1.5 cursor-ew-resize`} onMouseDown={start("West")} />
      <div className={`${base} inset-y-3 right-0 w-1.5 cursor-ew-resize`} onMouseDown={start("East")} />
      {vertical && (
        <>
          <div className={`${base} inset-x-3 bottom-0 h-1.5 cursor-ns-resize`} onMouseDown={start("South")} />
          <div className={`${base} bottom-0 left-0 size-3 cursor-nesw-resize`} onMouseDown={start("SouthWest")} />
          <div className={`${base} bottom-0 right-0 size-3 cursor-nwse-resize`} onMouseDown={start("SouthEast")} />
        </>
      )}
    </>
  );
}
