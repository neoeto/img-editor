import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { useEditorStore } from "../store";
import {
  applyEffect,
  deleteLayer,
  deselect,
  exportImage,
  floodFill,
  getState,
  getSelectionMask,
  hasTransparency,
  openImage,
  redo,
  reorderLayer,
  selectActiveLayer,
  toggleLayerVisibility,
  undo,
} from "./ipc";
import { alphaEraseEffect, recolorEffect } from "./color";
import type { CombineMode, ExportFormat } from "./types";

async function sync() {
  const snap = await getState();
  useEditorStore.getState().syncSnapshot(snap);
}

export async function openDialogAction() {
  const path = await openDialog({
    multiple: false,
    filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
  });
  if (typeof path !== "string" || !path) return;
  try {
    const frame = await openImage(path);
    useEditorStore.getState().setComposite(frame);
    useEditorStore.getState().clearSelection();
    await sync();
    useEditorStore.getState().setStatus(null);
  } catch (e) {
    useEditorStore.getState().setStatus(String(e));
  }
}

export async function floodFillAction(
  seedX: number,
  seedY: number,
  modeOverride?: CombineMode,
) {
  const { tolerance, featherRadius, combineMode } = useEditorStore.getState();
  const mode = modeOverride ?? combineMode;
  try {
    const contour = await floodFill(seedX, seedY, tolerance, featherRadius, mode);
    const mask = await getSelectionMask();
    useEditorStore.getState().setContour(contour);
    useEditorStore.getState().setSelectionMask(mask);
    await sync();
  } catch (e) {
    useEditorStore.getState().setStatus(String(e));
  }
}

export async function deselectAction() {
  await deselect();
  useEditorStore.getState().clearSelection();
  await sync();
}

async function commitSelection(effect: ReturnType<typeof recolorEffect>) {
  const { hasLiveSelection } = useEditorStore.getState();
  if (!hasLiveSelection) {
    useEditorStore.getState().setStatus("Click the image to make a selection first");
    return;
  }
  try {
    const frame = await applyEffect(effect);
    useEditorStore.getState().setComposite(frame);
    useEditorStore.getState().clearSelection();
    await sync();
    useEditorStore.getState().setStatus(null);
  } catch (e) {
    useEditorStore.getState().setStatus(String(e));
  }
}

export function applyRecolorAction() {
  const { recolorColor } = useEditorStore.getState();
  return commitSelection(recolorEffect(recolorColor));
}

export function applyAlphaEraseAction() {
  const { alphaAmount } = useEditorStore.getState();
  return commitSelection(alphaEraseEffect(alphaAmount));
}

async function refreshComposite(getter: () => Promise<{ rgba: Uint8Array; width: number; height: number }>) {
  try {
    const frame = await getter();
    useEditorStore.getState().setComposite(frame);
    await sync();
  } catch (e) {
    useEditorStore.getState().setStatus(String(e));
  }
}

export function toggleVisibilityAction(id: number) {
  return refreshComposite(() => toggleLayerVisibility(id));
}
export function deleteLayerAction(id: number) {
  return refreshComposite(() => deleteLayer(id));
}
export function reorderLayerAction(from: number, to: number) {
  return refreshComposite(() => reorderLayer(from, to));
}
export function selectActiveLayerAction(id: number) {
  return selectActiveLayer(id).then(sync);
}
export function undoAction() {
  return refreshComposite(() => undo());
}
export function redoAction() {
  return refreshComposite(() => redo());
}

export async function exportDialogAction(format: ExportFormat) {
  const ext = format;
  const path = await saveDialog({
    filters: [{ name: format.toUpperCase(), extensions: [ext] }],
  });
  if (!path) return;
  if (format === "jpeg") {
    try {
      const transparent = await hasTransparency();
      if (transparent) {
        const ok = confirm(
          "The image has transparent regions. JPEG cannot store transparency — it will be flattened to white. Continue?",
        );
        if (!ok) return;
      }
    } catch {
      // ignore check failure, proceed
    }
  }
  try {
    await exportImage(format, path);
    useEditorStore.getState().setStatus(`Exported to ${path}`);
  } catch (e) {
    useEditorStore.getState().setStatus(String(e));
  }
}
