import { useEffect } from "react";
import { CanvasStage } from "./components/CanvasStage";
import { LayerPanel } from "./components/LayerPanel";
import { Toolbar } from "./components/Toolbar";
import { ToolPanel } from "./components/ToolPanel";
import { useEditorStore } from "./store";
import { deselectAction, redoAction, undoAction } from "./lib/actions";

export default function App() {
  const status = useEditorStore((s) => s.status);
  const hasDoc = useEditorStore((s) => s.width > 0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) redoAction();
        else undoAction();
      } else if (e.key === "Escape" && hasDoc) {
        deselectAction();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hasDoc]);

  return (
    <div className="flex h-full flex-col">
      <Toolbar />
      <div className="flex min-h-0 flex-1">
        <ToolPanel />
        <CanvasStage />
        <LayerPanel />
      </div>
      <div className="h-6 truncate border-t border-neutral-700 bg-neutral-900 px-3 text-[11px] leading-6 text-neutral-500">
        {status ?? "Click the image to magic-wand select · Shift=add · Alt=subtract · Esc=deselect · Cmd/Ctrl+Z=undo"}
      </div>
    </div>
  );
}
