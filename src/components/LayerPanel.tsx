import { DndContext, closestCenter, type DragEndEvent } from "@dnd-kit/core";
import {
  SortableContext,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { Eye, EyeOff, GripVertical, Trash2 } from "lucide-react";
import { useEditorStore } from "../store";
import {
  deleteLayerAction,
  reorderLayerAction,
  selectActiveLayerAction,
  toggleVisibilityAction,
} from "../lib/actions";
import type { LayerMeta } from "../lib/types";

function LayerRow({ layer }: { layer: LayerMeta }) {
  const activeLayerId = useEditorStore((s) => s.activeLayerId);
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } =
    useSortable({ id: layer.id });
  const active = activeLayerId === layer.id;

  return (
    <div
      ref={setNodeRef}
      style={{
        transform: CSS.Transform.toString(transform),
        transition,
        opacity: isDragging ? 0.4 : 1,
      }}
      className={`flex items-center gap-1.5 rounded px-1.5 py-1 text-xs ${
        active ? "bg-blue-600/40 ring-1 ring-blue-500" : "hover:bg-neutral-700"
      }`}
    >
      <button
        {...attributes}
        {...listeners}
        className="cursor-grab text-neutral-500 hover:text-neutral-300"
        aria-label="drag"
      >
        <GripVertical size={12} />
      </button>
      <button
        onClick={() => toggleVisibilityAction(layer.id)}
        className="text-neutral-400 hover:text-neutral-100"
        title={layer.visible ? "hide" : "show"}
      >
        {layer.visible ? <Eye size={13} /> : <EyeOff size={13} />}
      </button>
      <span
        onClick={() => selectActiveLayerAction(layer.id)}
        className="flex-1 cursor-default truncate"
      >
        {layer.name}
      </span>
      <button
        onClick={() => deleteLayerAction(layer.id)}
        className="text-neutral-500 hover:text-red-400"
        title="delete"
      >
        <Trash2 size={12} />
      </button>
    </div>
  );
}

export function LayerPanel() {
  const layers = useEditorStore((s) => s.layers);

  const onDragEnd = (e: DragEndEvent) => {
    const { active, over } = e;
    if (!over || active.id === over.id) return;
    const from = layers.findIndex((l) => l.id === active.id);
    const to = layers.findIndex((l) => l.id === over.id);
    if (from < 0 || to < 0) return;
    reorderLayerAction(from, to);
  };

  return (
    <div className="flex w-64 flex-col border-l border-neutral-700 bg-neutral-900">
      <div className="border-b border-neutral-700 px-3 py-2 text-xs font-semibold uppercase tracking-wide text-neutral-400">
        Layers
      </div>
      <div className="flex-1 overflow-y-auto p-2">
        {layers.length === 0 ? (
          <div className="px-1 py-4 text-center text-xs text-neutral-600">
            No adjustment layers yet. Select a region and apply an effect.
          </div>
        ) : (
          <DndContext collisionDetection={closestCenter} onDragEnd={onDragEnd}>
            <SortableContext
              items={layers.map((l) => l.id)}
              strategy={verticalListSortingStrategy}
            >
              <div className="flex flex-col gap-1">
                {layers.map((l) => (
                  <LayerRow key={l.id} layer={l} />
                ))}
              </div>
            </SortableContext>
          </DndContext>
        )}
      </div>
    </div>
  );
}
