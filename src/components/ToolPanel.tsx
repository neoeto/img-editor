import { Eraser, Paintbrush, SquareDashedMousePointer } from "lucide-react";
import { useEditorStore } from "../store";
import {
  applyAlphaEraseAction,
  applyRecolorAction,
  deselectAction,
} from "../lib/actions";
import type { CombineMode } from "../lib/types";

function Label({ children }: { children: React.ReactNode }) {
  return <div className="mb-1 text-xs font-medium text-neutral-400">{children}</div>;
}

function ModeButton({
  active,
  onClick,
  children,
}: {
  active: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      onClick={onClick}
      className={`flex-1 rounded px-2 py-1 text-xs ${
        active ? "bg-blue-600 text-white" : "bg-neutral-700 text-neutral-300 hover:bg-neutral-600"
      }`}
    >
      {children}
    </button>
  );
}

export function ToolPanel() {
  const tolerance = useEditorStore((s) => s.tolerance);
  const featherRadius = useEditorStore((s) => s.featherRadius);
  const combineMode = useEditorStore((s) => s.combineMode);
  const recolorColor = useEditorStore((s) => s.recolorColor);
  const alphaAmount = useEditorStore((s) => s.alphaAmount);
  const setTolerance = useEditorStore((s) => s.setTolerance);
  const setFeatherRadius = useEditorStore((s) => s.setFeatherRadius);
  const setCombineMode = useEditorStore((s) => s.setCombineMode);
  const setRecolorColor = useEditorStore((s) => s.setRecolorColor);
  const setAlphaAmount = useEditorStore((s) => s.setAlphaAmount);

  return (
    <div className="flex w-56 flex-col gap-4 overflow-y-auto border-r border-neutral-700 bg-neutral-900 p-3">
      <div>
        <Label>
          <span className="inline-flex items-center gap-1">
            <SquareDashedMousePointer size={13} /> Selection Mode
          </span>
        </Label>
        <div className="flex gap-1">
          <ModeButton active={combineMode === "replace"} onClick={() => setCombineMode("replace" as CombineMode)}>
            New
          </ModeButton>
          <ModeButton active={combineMode === "add"} onClick={() => setCombineMode("add" as CombineMode)}>
            Add (Shift)
          </ModeButton>
          <ModeButton active={combineMode === "subtract"} onClick={() => setCombineMode("subtract" as CombineMode)}>
            Sub (Alt)
          </ModeButton>
        </div>
      </div>

      <div>
        <Label>Tolerance: {tolerance}</Label>
        <input
          type="range"
          min={0}
          max={255}
          value={tolerance}
          onChange={(e) => setTolerance(Number(e.target.value))}
          className="w-full accent-blue-500"
        />
      </div>

      <div>
        <Label>Feather: {featherRadius}px</Label>
        <input
          type="range"
          min={0}
          max={8}
          value={featherRadius}
          onChange={(e) => setFeatherRadius(Number(e.target.value))}
          className="w-full accent-blue-500"
        />
      </div>

      <button
        onClick={deselectAction}
        className="rounded bg-neutral-700 px-2 py-1 text-xs text-neutral-300 hover:bg-neutral-600"
      >
        Deselect (Esc)
      </button>

      <div className="h-px bg-neutral-700" />

      <div>
        <Label>
          <span className="inline-flex items-center gap-1">
            <Paintbrush size={13} /> Recolor
          </span>
        </Label>
        <input
          type="color"
          value={recolorColor}
          onChange={(e) => setRecolorColor(e.target.value)}
          className="mb-2 h-8 w-full cursor-pointer rounded bg-neutral-800"
        />
        <button
          onClick={applyRecolorAction}
          className="w-full rounded bg-blue-600 px-2 py-1.5 text-sm text-white hover:bg-blue-500"
        >
          Apply Recolor
        </button>
      </div>

      <div>
        <Label>
          <span className="inline-flex items-center gap-1">
            <Eraser size={13} /> Alpha Erase
          </span>
        </Label>
        <input
          type="range"
          min={0}
          max={100}
          value={Math.round(alphaAmount * 100)}
          onChange={(e) => setAlphaAmount(Number(e.target.value) / 100)}
          className="mb-2 w-full accent-blue-500"
        />
        <button
          onClick={applyAlphaEraseAction}
          className="w-full rounded bg-blue-600 px-2 py-1.5 text-sm text-white hover:bg-blue-500"
        >
          Apply Erase
        </button>
      </div>
    </div>
  );
}
