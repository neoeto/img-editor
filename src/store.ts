import { create } from "zustand";
import type { SelectionMask } from "./lib/ipc";
import type {
  CombineMode,
  CompositeFrame,
  Contour,
  LayerId,
  LayerMeta,
  StateSnapshot,
} from "./lib/types";

interface EditorState {
  width: number;
  height: number;
  layers: LayerMeta[];
  activeLayerId: LayerId | null;
  hasLiveSelection: boolean;
  contour: Contour;
  selectionMask: SelectionMask | null;
  canUndo: boolean;
  canRedo: boolean;
  tolerance: number;
  featherRadius: number;
  combineMode: CombineMode;
  recolorColor: string;
  alphaAmount: number;
  status: string | null;
  composite: CompositeFrame | null;

  setTolerance: (v: number) => void;
  setFeatherRadius: (v: number) => void;
  setCombineMode: (m: CombineMode) => void;
  setRecolorColor: (c: string) => void;
  setAlphaAmount: (a: number) => void;
  setStatus: (s: string | null) => void;
  setContour: (c: Contour) => void;
  setSelectionMask: (m: SelectionMask | null) => void;
  clearSelection: () => void;
  syncSnapshot: (s: StateSnapshot) => void;
  setComposite: (f: CompositeFrame) => void;
}

export const useEditorStore = create<EditorState>((set) => ({
  width: 0,
  height: 0,
  layers: [],
  activeLayerId: null,
  hasLiveSelection: false,
  contour: [],
  selectionMask: null,
  canUndo: false,
  canRedo: false,
  tolerance: 32,
  featherRadius: 1,
  combineMode: "replace",
  recolorColor: "#3b82f6",
  alphaAmount: 1,
  status: null,
  composite: null,
  setTolerance: (tolerance) => set({ tolerance }),
  setFeatherRadius: (featherRadius) => set({ featherRadius }),
  setCombineMode: (combineMode) => set({ combineMode }),
  setRecolorColor: (recolorColor) => set({ recolorColor }),
  setAlphaAmount: (alphaAmount) => set({ alphaAmount }),
  setStatus: (status) => set({ status }),
  setContour: (contour) => set({ contour }),
  setSelectionMask: (selectionMask) => set({ selectionMask }),
  clearSelection: () => set({ contour: [], selectionMask: null, hasLiveSelection: false }),
  syncSnapshot: (s) =>
    set({
      width: s.width,
      height: s.height,
      layers: s.layers,
      activeLayerId: s.active_layer,
      hasLiveSelection: s.has_live_selection,
      canUndo: s.can_undo,
      canRedo: s.can_redo,
    }),
  setComposite: (f) => set({ composite: f, width: f.width, height: f.height }),
}));
