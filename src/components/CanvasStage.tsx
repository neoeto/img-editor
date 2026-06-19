import { useEffect, useRef } from "react";
import { TransformComponent, TransformWrapper } from "react-zoom-pan-pinch";
import { useEditorStore } from "../store";
import { floodFillAction } from "../lib/actions";
import type { CombineMode } from "../lib/types";

export function CanvasStage() {
  const composite = useEditorStore((s) => s.composite);
  const contour = useEditorStore((s) => s.contour);
  const selectionMask = useEditorStore((s) => s.selectionMask);
  const imageCanvasRef = useRef<HTMLCanvasElement>(null);
  const overlayCanvasRef = useRef<HTMLCanvasElement>(null);
  const fillBitmapRef = useRef<ImageBitmap | null>(null);

  useEffect(() => {
    const canvas = imageCanvasRef.current;
    const overlay = overlayCanvasRef.current;
    if (!canvas || !overlay || !composite) return;
    canvas.width = composite.width;
    canvas.height = composite.height;
    overlay.width = composite.width;
    overlay.height = composite.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    let cancelled = false;
    const imgData = new ImageData(
      new Uint8ClampedArray(composite.rgba.slice()),
      composite.width,
      composite.height,
    );
    createImageBitmap(imgData)
      .then((bmp) => {
        if (cancelled) {
          bmp.close();
          return;
        }
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        ctx.drawImage(bmp, 0, 0);
        bmp.close();
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [composite]);

  useEffect(() => {
    const overlay = overlayCanvasRef.current;
    if (!overlay) return;
    const prev = fillBitmapRef.current;
    fillBitmapRef.current = null;
    if (prev) prev.close();
    if (!selectionMask || selectionMask.width === 0) return;
    const { width, height, mask } = selectionMask;
    const rgba = new Uint8ClampedArray(width * height * 4);
    for (let i = 0; i < mask.length; i++) {
      const m = mask[i];
      if (m === 0) continue;
      const o = i * 4;
      rgba[o] = 255;
      rgba[o + 1] = 30;
      rgba[o + 2] = 30;
      rgba[o + 3] = Math.round((m / 255) * 110);
    }
    const imgData = new ImageData(rgba, width, height);
    let cancelled = false;
    createImageBitmap(imgData)
      .then((bmp) => {
        if (cancelled) {
          bmp.close();
        } else {
          fillBitmapRef.current = bmp;
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [selectionMask]);

  useEffect(() => {
    const canvas = overlayCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    if (contour.length === 0) {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      return;
    }
    let raf = 0;
    let offset = 0;
    const strokeAll = (color: string, off: number) => {
      ctx.strokeStyle = color;
      ctx.lineDashOffset = -off;
      for (const poly of contour) {
        if (poly.length < 2) continue;
        ctx.beginPath();
        ctx.moveTo(poly[0][0], poly[0][1]);
        for (let i = 1; i < poly.length; i++) {
          ctx.lineTo(poly[i][0], poly[i][1]);
        }
        ctx.stroke();
      }
    };
    const tick = () => {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      if (fillBitmapRef.current) {
        ctx.drawImage(fillBitmapRef.current, 0, 0);
      }
      ctx.setLineDash([6, 4]);
      ctx.lineWidth = 1.5;
      strokeAll("#000000", offset);
      strokeAll("#ffffff", offset + 5);
      offset = offset >= 24 ? 0 : offset + 0.5;
      raf = requestAnimationFrame(tick);
    };
    tick();
    return () => cancelAnimationFrame(raf);
  }, [contour]);

  const handleClick = async (e: React.MouseEvent<HTMLCanvasElement>) => {
    const { width, height } = useEditorStore.getState();
    const canvas = imageCanvasRef.current;
    if (!width || !height || !canvas) return;
    const rect = canvas.getBoundingClientRect();
    const x = Math.floor(((e.clientX - rect.left) / rect.width) * width);
    const y = Math.floor(((e.clientY - rect.top) / rect.height) * height);
    if (x < 0 || y < 0 || x >= width || y >= height) return;
    let mode: CombineMode | undefined;
    if (e.shiftKey) mode = "add";
    else if (e.altKey) mode = "subtract";
    await floodFillAction(x, y, mode);
  };

  return (
    <div className="flex-1 overflow-hidden bg-neutral-800">
      {!composite ? (
        <div className="flex h-full items-center justify-center text-neutral-500">
          Open an image to begin
        </div>
      ) : (
        <TransformWrapper centerOnInit minScale={0.1} maxScale={16} wheel={{ step: 0.08 }}>
          <TransformComponent
            wrapperStyle={{ width: "100%", height: "100%" }}
            contentStyle={{ display: "flex", alignItems: "center", justifyContent: "center" }}
          >
            <div
              className="relative shadow-2xl"
              style={{
                lineHeight: 0,
                backgroundImage:
                  "conic-gradient(#555 25%, #333 0 50%, #555 0 75%, #333 0)",
                backgroundSize: "16px 16px",
              }}
            >
              <canvas ref={imageCanvasRef} onClick={handleClick} className="block" />
              <canvas
                ref={overlayCanvasRef}
                className="pointer-events-none absolute inset-0"
              />
            </div>
          </TransformComponent>
        </TransformWrapper>
      )}
    </div>
  );
}
