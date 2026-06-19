import { FolderOpen, Redo2, Undo2 } from "lucide-react";
import { useEditorStore } from "../store";
import { exportDialogAction, openDialogAction, redoAction, undoAction } from "../lib/actions";
import type { ExportFormat } from "../lib/types";

function Btn(props: React.ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      {...props}
      className={`flex items-center gap-1 rounded px-2 py-1 text-sm text-neutral-200 hover:bg-neutral-700 disabled:cursor-not-allowed disabled:opacity-40 ${props.className ?? ""}`}
    />
  );
}

export function Toolbar() {
  const canUndo = useEditorStore((s) => s.canUndo);
  const canRedo = useEditorStore((s) => s.canRedo);
  const hasDoc = useEditorStore((s) => s.width > 0);

  return (
    <div className="flex h-12 items-center gap-1 border-b border-neutral-700 bg-neutral-900 px-3">
      <Btn onClick={openDialogAction}>
        <FolderOpen size={16} /> Open
      </Btn>
      <div className="mx-2 h-6 w-px bg-neutral-700" />
      <Btn onClick={undoAction} disabled={!canUndo}>
        <Undo2 size={16} /> Undo
      </Btn>
      <Btn onClick={redoAction} disabled={!canRedo}>
        <Redo2 size={16} /> Redo
      </Btn>
      <div className="mx-2 h-6 w-px bg-neutral-700" />
      <span className="text-xs text-neutral-500">Export:</span>
      {(["png", "jpeg", "webp"] as ExportFormat[]).map((f) => (
        <Btn key={f} onClick={() => exportDialogAction(f)} disabled={!hasDoc} className="uppercase">
          {f}
        </Btn>
      ))}
    </div>
  );
}
