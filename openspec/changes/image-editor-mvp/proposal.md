## Why

Quick, targeted image edits — "select this blue sky and recolor it", "erase the background of this icon to transparent" — shouldn't require launching a heavyweight editor like Photoshop. There is no lightweight, focused desktop tool built around the single most useful interaction for these jobs: click-to-select-by-color, then non-destructively adjust the selected region. We build exactly that, as a small, fast, cross-platform Tauri app. Non-destructive editing (layers + masks) is chosen over direct pixel mutation so every edit stays reversible and stackable, which is the difference between a toy and a tool people trust.

## What Changes

This is a greenfield project — the first version of the application. We introduce:

- **Tauri desktop shell** (Rust backend + React/TypeScript frontend), cross-platform, small footprint.
- **Open / export pipeline**: read PNG / JPEG / WebP; write PNG (preserving alpha) and JPEG/WebP.
- **Magic-wand selection tool**: click a pixel → flood-fill all connected pixels within a tunable **RGB-distance tolerance**; **default 1–2px feather** on selection edges; **Shift = add**, **Alt = subtract** to build composite selections.
- **Non-destructive layer model**: each committed operation becomes an *adjustment layer* carrying an `effect` (recolor, alpha-erase) and a `mask` (the committed selection). Layer stack with show/hide, select, reorder, delete.
- **Compositing engine**: renders the layer stack onto the base image to produce display/export pixels. MVP uses full recompute; the engine interface reserves extension points for incremental caching later.
- **Undo / redo** via a command stack (`AddLayer` / `RemoveLayer` / `UpdateLayer` / `Reorder`) on the document state — near-free because edits are structural, not pixel snapshots.
- **Selection visualization**: marching-ants animated outline over the live selection on an overlay canvas.
- **Editor UI**: canvas viewport (fit + zoom), layer panel, tolerance/feather sliders, color picker, opacity control, undo/redo buttons, open/save actions.

Out of scope for MVP (non-goals): freehand/lasso/brush selection, geometric selection (rectangle/ellipse), multi-document tabs, filters (blur/sharpen/etc.), RAW support, adjustment-layer opacity-per-layer, CMYK, batch processing.

## Capabilities

### New Capabilities

- `image-io`: Open image files (PNG/JPEG/WebP) for editing and export the composited result back to disk, with correct alpha-channel handling (alpha-erase requires alpha-preserving formats on export).
- `magic-wand-selection`: The selection tool — flood-fill by RGB-distance tolerance + 4-connectivity, configurable feather, add/subtract selection modes, and the live marching-ants visualization of the current selection.
- `adjustment-layers`: The non-destructive document model — a layer stack where each adjustment layer is an `effect` (recolor / alpha-erase) bound to a `mask`, with visibility/select/reorder/delete and an undo-redo command stack over document mutations.
- `compositing`: Rendering the base image plus the ordered adjustment layers (each effect applied through its mask) into final pixels for display and export, via full recompute in the MVP with reserved extension points for incremental caching.

### Modified Capabilities

<!-- None — this is the initial greenfield change. No existing specs to modify. -->

## Impact

- **New project, no existing code affected.** `package.json` is currently an empty stub and will be replaced by the Tauri project scaffold.
- **Tech stack introduced**: Tauri v2 (Rust backend), React + TypeScript (frontend), Rust crates for image decoding/encoding and processing (`image`, `imageproc` and peers).
- **New dependencies** (backend): `image`, `imageproc`, `tauri`, and flood-fill/blur primitives. (frontend): React, a UI component library (e.g. shadcn/ui), a lightweight state store (e.g. Zustand).
- **Cross-platform desktop binaries**: macOS, Windows, Linux targets via Tauri.
- **No external services / network**: fully local, offline-capable image editing.
