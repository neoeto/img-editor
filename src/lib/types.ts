export type LayerId = number;

export type Effect =
  | { kind: "Recolor"; params: { color: [number, number, number, number] } }
  | { kind: "AlphaErase"; params: { amount: number } };

export interface LayerMeta {
  id: LayerId;
  name: string;
  visible: boolean;
  effect: Effect;
}

export type CombineMode = "replace" | "add" | "subtract" | "intersect";

export type ExportFormat = "png" | "jpeg" | "webp";

export interface StateSnapshot {
  width: number;
  height: number;
  layers: LayerMeta[];
  active_layer: LayerId | null;
  can_undo: boolean;
  can_redo: boolean;
  has_live_selection: boolean;
}

export type Contour = number[][][];

export interface CompositeFrame {
  rgba: Uint8Array;
  width: number;
  height: number;
}
