import { invoke } from "@tauri-apps/api/core";
import type {
  CombineMode,
  CompositeFrame,
  Contour,
  Effect,
  ExportFormat,
  LayerId,
  StateSnapshot,
} from "./types";

export function parseComposite(buf: ArrayBuffer): CompositeFrame {
  const view = new DataView(buf);
  const len = buf.byteLength;
  const width = view.getUint32(len - 8, true);
  const height = view.getUint32(len - 4, true);
  const rgba = new Uint8Array(buf.slice(0, len - 8));
  return { rgba, width, height };
}

export async function openImage(path: string): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("open_image", { path });
  return parseComposite(buf);
}

export async function getState(): Promise<StateSnapshot> {
  return invoke<StateSnapshot>("get_state");
}

export async function floodFill(
  seedX: number,
  seedY: number,
  tolerance: number,
  featherRadius: number,
  mode: CombineMode,
): Promise<Contour> {
  return invoke<Contour>("flood_fill", {
    seedX,
    seedY,
    tolerance,
    featherRadius,
    mode,
  });
}

export interface SelectionMask {
  mask: Uint8Array;
  width: number;
  height: number;
}

export async function getSelectionMask(): Promise<SelectionMask> {
  const buf = await invoke<ArrayBuffer>("get_selection_mask");
  const view = new DataView(buf);
  const len = buf.byteLength;
  const width = view.getUint32(len - 8, true);
  const height = view.getUint32(len - 4, true);
  const mask = new Uint8Array(buf.slice(0, len - 8));
  return { mask, width, height };
}

export async function deselect(): Promise<void> {
  await invoke<void>("deselect");
}

export async function applyEffect(effect: Effect): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("apply_effect", { effect });
  return parseComposite(buf);
}

export async function toggleLayerVisibility(id: LayerId): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("toggle_layer_visibility", { id });
  return parseComposite(buf);
}

export async function deleteLayer(id: LayerId): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("delete_layer", { id });
  return parseComposite(buf);
}

export async function reorderLayer(from: number, to: number): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("reorder_layer", { from, to });
  return parseComposite(buf);
}

export async function selectActiveLayer(id: LayerId): Promise<void> {
  await invoke<void>("select_active_layer", { id });
}

export async function updateLayerParams(id: LayerId, effect: Effect): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("update_layer_params", { id, effect });
  return parseComposite(buf);
}

export async function undo(): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("undo");
  return parseComposite(buf);
}

export async function redo(): Promise<CompositeFrame> {
  const buf = await invoke<ArrayBuffer>("redo");
  return parseComposite(buf);
}

export async function hasTransparency(): Promise<boolean> {
  return invoke<boolean>("has_transparency");
}

export async function exportImage(format: ExportFormat, path: string): Promise<void> {
  await invoke<void>("export_image", { format, path });
}
