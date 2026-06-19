## Context

This change (`image-editor-mvp`) introduces a greenfield Tauri 2 desktop image editor. There is no existing codebase to integrate with; `package.json` is an empty stub. The product is a focused magic-wand-driven, non-destructive editor: click to select by color similarity, apply recolor or alpha-erase as adjustment layers, export. The architecture must support ~4000×3000 (~12Mpx) images interactively on a laptop.

The user-facing decisions (Tauri + React, RGB-tolerance magic wand, layer+mask model, alpha-erase, full-recompute MVP with reserved caching hooks) were made during explore and are captured in `proposal.md` and `specs/`. This document records the **technical HOW** and the trade-offs behind each choice, grounded in three research investigations (Tauri v2 IPC, Rust flood-fill/crates, React canvas-editor architecture). A production-grade reference project matching our exact stack — [CyberTimon/RapidRAW](https://github.com/CyberTimon/RapidRAW) (8.5k⭐, Tauri 2 + React + Zustand + Rust, non-destructive) — resolves most open architecture questions by example and is the canonical model to imitate.

## Goals / Non-Goals

**Goals:**
- Define the Rust↔frontend IPC contract for large binary (pixels, masks) that avoids the JSON-number-array catastrophe.
- Specify the magic-wand core algorithm (scanline flood fill + Chebyshev tolerance + box-blur feather + mask boolean ops) and crate choices.
- Specify the compositing engine contract with reserved incremental-caching extension points (MVP = full recompute).
- Specify the frontend rendering path (`createImageBitmap` + `drawImage`), marching-ants overlay, Zustand store shape, and undo model.
- Pin the crate/dependency list.

**Non-Goals:**
- GPU/wgpu acceleration (RapidRAW uses wgpu; we deliberately stay CPU + rayon for MVP simplicity — a future change).
- Incremental compositing cache implementation (only the hooks are reserved).
- Multi-document, filters, brushes, RAW — out of scope per proposal.
- Android/Linux raw-IPC edge cases (desktop-only MVP).

## Decisions

### D1. Tauri IPC: `tauri::ipc::Response` for Rust→JS, `ipc::Request` for JS→Rust binaries

**Choice.** One-shot Rust→JS transfers (composited RGBA buffer, final mask, contour polylines) return `tauri::ipc::Response::new(Vec<u8>)`. JS receives an `ArrayBuffer` (wrapped as `new Uint8Array(buf)`). JS→Rust large payloads (e.g. a canvas `ImageData` to process) use `invoke(cmd, arrayBuffer, { headers })` and a `tauri::ipc::Request` body. Small structured args (coords, params) use default `invoke({ ... })` JSON.

**Rationale.** Returning a bare `Vec<u8>` from a `#[tauri::command]` serializes it as a **JSON array of numbers** — benchmarks ([tauri-bin-transfer-bench](https://github.com/Insopitus/tauri-bin-transfer-bench)) show ~5× slowdown vs base64 on a 3.3MB PNG, catastrophic on our ~48MB composites. `Response` ships raw bytes over the custom `ipc://` fetch protocol, bypassing serde entirely. The official [Tauri "Calling Rust" docs](https://v2.tauri.app/develop/calling-rust/) mandate exactly this: *"To return array buffers in an optimized way, use `tauri::ipc::Response`."*

**Metadata-alongside-bytes.** A `Response` body is bytes-only; to attach dimensions/stride we follow the official `fs` plugin pattern ([plugins-workspace/fs/commands.rs](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/fs/src/commands.rs)): append small metadata as trailing fixed-width bytes (e.g. `u32 width`, `u32 height` at the tail) and slice on the JS side. Cleaner alternative for non-pixel returns (contour polylines) is serde JSON — those are small, so JSON is fine there.

**Streaming.** For future progressive/preview flows (e.g. live preview during a slider drag), `tauri::ipc::Channel<T>` is the reserved path ([Calling the Frontend docs](https://v2.tauri.app/develop/calling-frontend/)). Not used in MVP.

**Reference implementations.** [mg-chao/snow-shot](https://github.com/mg-chao/snow-shot) (screenshot tool: `Response` + `invoke<ArrayBuffer>`, closest analog), [CapSoftware/Cap](https://github.com/CapSoftware/Cap) (`Channel<FramesRendered>` for export progress).

**Alternative considered.** Shared memory / Transferables (like Web Worker `postMessage` with transfer list) — **does not exist** in Tauri v2 IPC. One Rust→WebView copy is unavoidable; we accept it and minimize round-trips.

### D2. Magic-wand core: custom scanline flood fill (NOT `imageproc::flood_fill`)

**Choice.** Implement scanline (span-based) flood fill ourselves with an inlined Chebyshev-tolerance predicate. Do **not** reuse `imageproc::flood_fill`.

**Rationale.** `imageproc::flood_fill` ([image-rs/imageproc `fill.rs`](https://github.com/image-rs/imageproc/blob/c8764ff1d419d208f0cf52abb905bcd920a6fe47/src/drawing/fill.rs)) implements the correct Heckbert span-filling algorithm but its `P: Pixel + PartialEq` bound means **exact equality only — no tolerance parameter**. Tolerance is the entire point of a magic wand. The algorithm shape is worth imitating; the predicate must be ours.

**Algorithm details** (modeled on [PaintFE `fill_magic.rs`](https://github.com/kylejckson/PaintFE/blob/635eba1734032294c7cec02adb8f048cb375383e/src/ui/panels/tools/behavior/raster/fill_magic.rs)):
- Operate on a **flat `&[u8]` RGBA8 slice** (`RgbaImage::as_raw()`), never `get_pixel()` per pixel (bounds-check + index math overhead).
- Use a `Vec<(u32,u32)>` stack (DFS ordering); scanline push reduces queue ops ~4× vs per-pixel BFS and is cache-friendly (sequential row access).
- The output `mask: Vec<u8>` **doubles as the visited array** (0 = unvisited, 255 = filled) — halves memory, one cache line.
- `#[inline(always)]` on the `pix()` index helper and `matches()` predicate — called billions of times.
- Track a bounding box during fill (enables future dirty-rect rendering).

**Scanline vs per-pixel BFS.** Confirmed by [tola-rs/tola-ssg `floodfill.rs`](https://github.com/tola-rs/tola-ssg/blob/7f459eda57ee04078049f047c7f0095e56ee6f41/src/image/background/floodfill.rs): *"Compared to pixel-by-pixel BFS, scanline fill reduces queue operations for large contiguous regions and improves cache locality."* Recursive DFS is forbidden — it stack-overflows on 12Mpx images.

### D3. Tolerance metric: Chebyshev (L∞), not Euclidean

**Choice.** `matches(pixel, seed, tol) = max(|ΔR|, |ΔG|, |ΔB|) <= tol`.

**Rationale.** Per the flood-fill research: Chebyshev needs 3 subtractions + 2 `max` + 1 compare (no multiply, no sqrt) vs Euclidean's 3 multiplies + 3 adds + sqrt (or 3 multiplies + compare-to-`tol²` without sqrt). On a 12Mpx inner loop this is **~3× faster** — saving roughly a second per click. It also **matches Photoshop/GIMP** magic-wand behavior, so users get a familiar tolerance-slider feel with zero learning curve. PaintFE ships exactly this. This updates the original explore decision (Euclidean) — see `magic-wand-selection/spec.md`.

**Alternative considered.** Squared-Euclidean `dr²+dg²+db² <= tol²` (skip the sqrt) — still 3 multiplies worse than Chebyshev with no perceptual upside for a tolerance slider. Rejected.

### D4. Feathering: separable box-blur (3-pass) on the u8 mask

**Choice.** Feather selection edges with a separable box-blur over the `GrayImage` mask, radius ~1–2px default. Three successive box-blur passes approximate a Gaussian visually (Dawson's theorem), so a "true" Gaussian is unnecessary at small radii.

**Rationale.** PaintFE's `blur_grayscale` ([`ops/ai.rs`](https://github.com/kylejckson/PaintFE/blob/635eba1734032294c7cec02adb8f048cb375383e/src/ops/ai.rs)) uses exactly this for edge feathering. It's O(W·H) with a sliding window regardless of radius, and <50ms on 12Mpx at small radii. For a future larger feather (4–8px) we switch to [`imageproc::filter::gaussian_blur_f32`](https://github.com/image-rs/imageproc/blob/c8764ff1d419d208f0cf52abb905bcd920a6fe47/src/filter/mod.rs) (`sigma ≈ radius/2`).

**Alternative considered.** True Gaussian always — rejected as over-engineering for the MVP's 1–2px default where box-blur is visually indistinguishable and cheaper.

### D5. Mask boolean ops: Photoshop t-norms on flat slices, rayon-parallelized

**Choice.** Selection add/subtract/intersect operate on flat `&mut [u8]` masks via `rayon::par_chunks_mut`, with these formulas:

| Op | Formula | Semantics |
|----|---------|-----------|
| Replace | `raw` | — |
| Add (union) | `a.max(b)` | idempotent union |
| Subtract | `(a as u16 * (255 - b as u16) / 255) as u8` | Photoshop complement (smooth on feathered masks) |
| Intersect | `(a as u16 * b as u16 / 255) as u8` | product t-norm (smooth) |

**Rationale.** PaintFE's `merge_magic_wand_masks` ([`fill_magic.rs`](https://github.com/kylejckson/PaintFE/blob/635eba1734032294c7cec02adb8f048cb375383e/src/ui/panels/tools/behavior/raster/fill_magic.rs)) uses these. **Critical nuance:** because our masks are feathered (0..255, not 0/1), the correct combine semantics are **product t-norm / probabilistic complement** (`a*b/255`, `a*(255-b)/255`), not Boolean `min`/`saturating_sub`. Boolean ops produce hard artifacts on soft edges; the product formulas are what Photoshop uses and remain smooth. The earlier spec draft listed `min`/`saturating_sub` for intersect/subtract — design refines this to the product forms.

**rayon.** Chunk size ~4096 (or per-row) balances task overhead vs cache locality. Never use `get_pixel`/`put_pixel` in a hot mask loop.

### D6. Compositing engine: full recompute, with reserved caching hooks

**Choice.** MVP composites from the base layer through all visible adjustment layers on every document mutation. The engine interface **reserves** two hooks so incremental caching can be added later without breaking callers:
- Each `AdjustmentLayer` exposes a `cache_key()` derived from its effect params + mask content hash.
- The engine exposes `composite_from_layer(doc, start_index) -> Vec<u8>` so a future optimizer recomputes only layers at/above the changed index.

**Effect application** (per spec `compositing/spec.md`):
- **Recolor**: `out.rgb = orig.rgb * (1 - m/255) + target.rgb * (m/255)`; alpha unchanged.
- **Alpha-erase**: `out.a = orig.a * (1 - amount * m/255)`.

**Rationale.** Per explore decision (user accepted the折中): with 1–3 layers in typical MVP usage, full recompute is already tens of ms on 12Mpx via rayon — well under perceptible latency. The cache-key + recompute-from-N hooks keep the door open without paying the correctness/invalidation-complexity tax now. This is the YAGNI-with-extension-points pattern.

**Performance budget** (8-core laptop, 4000×3000): flood fill ~50–150ms, box-blur feather ~30–60ms, mask op ~5–15ms (rayon), full composite over 1–3 layers ~20–80ms. All well within interactive thresholds.

### D7. Frontend rendering: `createImageBitmap` + `drawImage`, never `putImageData`

**Choice.** Per composited frame: `ArrayBuffer` (from `invoke`) → `Uint8ClampedArray` → `ImageData` → `createImageBitmap` (once) → `ctx.drawImage(bitmap)` per paint → `bitmap.close()`.

**Rationale.** `putImageData` is ~1000× slower than `drawImage` on large canvases ([benchmark](https://www.measurethat.net/Benchmarks/Show/20670/0/putimagedata-vs-drawimage-big-canvases); [Mozilla bug #1081887](https://bugzilla.mozilla.org/show_bug.cgi?id=1081887)) because it allocates a new surface per call, runs a per-byte premultiplied-alpha loop, and forces a CPU↔GPU round trip. `drawImage` of an `ImageBitmap` keeps pixels GPU-resident. `bitmap.close()` is mandatory to avoid GPU-memory/GC churn.

**Alternative considered.** RapidRAW sidesteps pixel-pushing entirely by returning an **encoded PNG/WebP URL** from Rust and rendering via `<img src>` — leveraging the browser's optimized decoder. This is attractive for full-frame updates and is the **reserved fallback** if raw-RGBA IPC proves slow on huge images. MVP uses raw RGBA (simpler, no encode cost), with the encoded-URL path noted as a known optimization.

### D8. Marching ants: two stacked canvases; contour computed in Rust

**Choice.** Two stacked `<canvas>` elements inside the zoom/pan wrapper:
- **Image canvas** (z=0): `drawImage(bitmap)`.
- **Overlay canvas** (z=1, `pointerEvents: 'none''): animated marching-ants via `requestAnimationFrame` + `ctx.setLineDash([6,4])` + `ctx.lineDashOffset = -offset`, with a white second-pass offset half a period for high contrast.

The selection **contour** is computed in **Rust** via marching squares over the boolean mask, returned as `Vec<Vec<[f32; 2]>>` polylines. The frontend only strokes polylines.

**Rationale.** Marching squares is pure arithmetic over a `Vec<u8>` — far cheaper in Rust than JS. Returning polylines keeps the overlay update cheap (no per-frame mask re-contouring) and decouples animation FPS from mask size. The `lineDashOffset` trick is the canonical MDN-documented technique. `pointerEvents: none` on the overlay is essential so clicks hit the image canvas.

### D9. State: Rust is the single source of truth for the document; React store mirrors metadata + UI

**Choice.** The `Document` (layer stack, masks, effect params, undo/redo command stack, base pixels) lives in **Rust** as `tauri::State`. React's Zustand store holds only: lightweight layer **metadata** (id, name, type, visibility, order, param summaries), the current **selection contour** (polylines from Rust), UI state (active tool, tolerance, feather, opacity, color), and viewport state (zoom/pan). React mutates the document by issuing commands to Rust; Rust returns the new lightweight state snapshot + the composited buffer.

**Rationale.** Pixels and masks are heavy (tens of MB); they must not round-trip through JSON or live duplicated in JS. Keeping them in Rust means pixel ops are zero-copy in Rust and cross IPC exactly once per frame (the composite). This mirrors how image data "stays in Rust, only summaries cross IPC" — the lesson from the [AssetHoard case study](https://assethoard.com/blog/when-120000-files-meet-tauri) (a 47s UI freeze from ferrying 70MB JSON across IPC). React is a **view + controller**, not the data owner.

**Undo/redo.** Per spec, the undo stack holds document-mutation **commands** (`AddLayer`/`RemoveLayer`/`UpdateLayer`/`Reorder`), not pixel snapshots — near-free because edits are structural. Undo applies a command's inverse in Rust and re-composites. The React store exposes `canUndo`/`canRedo` booleans + a history-index for the panel; it never holds the pixel history.

### D10. React store + history: Zustand with hand-rolled history (RapidRAW pattern)

**Choice.** A single Zustand `useEditorStore` with a hand-rolled `history` array + `historyIndex` for the **document-model slice** only (layer metadata, not pixels). `pushHistory` truncates the redo branch and caps at 50 entries. `pushHistory` is called on `pointerUp`/slider-release, **never on drag frames** (so a feather-slider drag = one undo step).

**Rationale.** RapidRAW's [`useEditorStore.ts`](https://github.com/CyberTimon/RapidRAW/blob/main/src/store/useEditorStore.ts) is the proven template for this exact stack. The `zundo` temporal middleware is rejected because (a) it snapshots whole state including potentially heavy refs, (b) the command stack already lives in Rust (D9) so JS only mirrors an index, making auto-snapshot middleware redundant.

**Store slicing.** All subscriptions use `useShallow` selectors (RapidRAW pattern) so components re-render only when their slice changes — critical with a store holding many fields.

### D11. Layer panel + pan/zoom: shadcn/ui + dnd-kit + react-zoom-pan-pinch

**Choice.**
- **Layer panel**: shadcn/ui base components + `@dnd-kit/sortable` for reorder + `lucide-react` icons. Row = drag handle · visibility eye · type icon · name · delete. Reorder dispatches one `pushHistory`.
- **Pan/zoom**: `react-zoom-pan-pinch` (`TransformWrapper`) wrapping both canvases — scroll-wheel zoom-to-cursor, pinch, momentum, fit-to-viewport on mount.

**Rationale.** Both are the de-facto choices validated by RapidRAW (same stack) and the broader shadcn community ([sadmann7/sortable](https://github.com/sadmann7/sortable), [shadcnblocks list-drag-reorder](https://www.shadcnblocks.com/component/list-panel/list-drag-reorder)). Fit-to-viewport math via `ResizeObserver` follows [RapidRAW `useImageRenderSize.ts`](https://github.com/CyberTimon/RapidRAW/blob/main/src/hooks/useImageRenderSize.ts). A future ROI-based progressive-render optimization (low-res when zoomed out, hi-res tiles when zoomed in) is enabled by reading `transformWrapperRef.instance.transformState` as RapidRAW does — reserved, not built in MVP.

## Risks / Trade-offs

- **[Rust single source of truth ⇒ React/Rust state sync complexity]** → Mitigation: React issues commands and receives back a full lightweight snapshot + composite; the React store is a derived cache, never independently mutated. Single round-trip per user action keeps consistency simple.
- **[No true zero-copy IPC ⇒ one Rust→WebView copy per frame]** → Mitigation: ship the composite once per document mutation (not per animation frame); reuse the `ImageBitmap` across paints until the document changes.
- **[Full recompute may stutter on huge images + many layers]** → Mitigation: D6 reserves `cache_key` + `composite_from_layer` hooks; benchmark early at 4000×3000 with 5 layers and add incremental caching if a frame exceeds ~100ms.
- **[Chebyshev vs Euclidean perceptual difference]** → Mitigation: Chebyshev matches Photoshop, so users perceive consistency rather than difference. Tolerance slider range will be tuned to feel natural (0–255 mapped).
- **[Marching-squares contour cost on large masks]** → Mitigation: computed in Rust only when the selection changes, throttled; the animation only advances `lineDashOffset` against cached polylines.
- **[Box-blur feather ≠ true Gaussian at large radii]** → Mitigation: switch to `imageproc::filter::gaussian_blur_f32` when/if we expose a >2px feather control (reserved).
- **[Desktop-only MVP; Android/Linux raw-IPC caveats]** → Out of scope; documented for a future cross-platform-mobile change (would require base64 fallback per [tauri#10573](https://github.com/tauri-apps/tauri/issues/10573)).
- **[Tauri/WebView2 memory pressure on very large images]** → Mitigation: `bitmap.close()` after each paint; consider the encoded-URL `<img>` path (D7 alternative) if GC churn appears.

## Open Questions

- **History cap**: 50 entries (Photoshop default) vs adaptive-by-memory — defer to implementation profiling.
- **Feather control exposure**: ship a fixed 1–2px default only (per spec), or expose a slider day-one? Proposal says default only; revisit if early testers ask.
- **Export metadata (EXIF) preservation**: out of scope for MVP per proposal, but worth confirming `image` crate's behavior on re-encode doesn't strip data users care about.
- **Single-document vs multi-tab window**: MVP is single-document (open replaces). Tauri multi-window is a future change.

## Reference Project

**[CyberTimon/RapidRAW](https://github.com/CyberTimon/RapidRAW)** (8.5k⭐) — identical stack (Tauri 2 + React + Zustand + Rust, non-destructive). Files to study before implementation:
- `src/store/useEditorStore.ts` — Zustand + history array template.
- `src/hooks/useImageRenderSize.ts` — fit-to-viewport via ResizeObserver.
- `src/hooks/useImageProcessing.ts` — transform-state-driven ROI progressive render.
- `src/components/panel/Editor.tsx` — undo/redo wiring + selector slicing.

Other references: [PaintFE](https://github.com/kylejckson/PaintFE) (Rust magic-wand flood fill + mask ops), [image-rs/imageproc `fill.rs`](https://github.com/image-rs/imageproc/blob/c8764ff1d419d208f0cf52abb905bcd920a6fe47/src/drawing/fill.rs) (scanline algorithm shape), [mg-chao/snow-shot](https://github.com/mg-chao/snow-shot) (Tauri image `Response` IPC), [CapSoftware/Cap](https://github.com/CapSoftware/Cap) (Tauri `Channel` streaming).
