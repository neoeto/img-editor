import type { Effect } from "./types";

export function hexToRgba(hex: string, alpha = 255): [number, number, number, number] {
  const clean = hex.replace("#", "");
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean;
  const r = parseInt(full.slice(0, 2), 16) || 0;
  const g = parseInt(full.slice(2, 4), 16) || 0;
  const b = parseInt(full.slice(4, 6), 16) || 0;
  return [r, g, b, alpha];
}

export function recolorEffect(hex: string): Effect {
  return { kind: "Recolor", params: { color: hexToRgba(hex) } };
}

export function alphaEraseEffect(amount: number): Effect {
  return { kind: "AlphaErase", params: { amount } };
}
