//! Compositing engine: render base + visible adjustment layers to RGBA.
//! MVP = full recompute; `composite_from_layer` is the reserved incremental hook (design D6).

use crate::doc::{AdjustmentLayer, Document, Effect};

pub fn composite(doc: &Document) -> Vec<u8> {
    composite_from_layer(doc, 0)
}

pub fn composite_from_layer(doc: &Document, _start_index: usize) -> Vec<u8> {
    let _ = _start_index;
    let mut out: Vec<u8> = doc.base.as_raw().clone();
    let w = doc.width() as usize;
    let h = doc.height() as usize;
    let n = w * h;
    for layer in doc.layers.iter().filter(|l| l.visible) {
        apply_layer(&mut out, n, layer);
    }
    out
}

fn apply_layer(out: &mut [u8], n: usize, layer: &AdjustmentLayer) {
    if layer.mask.len() < n {
        return;
    }
    let mask = &layer.mask;
    match &layer.effect {
        Effect::Recolor { color } => {
            for i in 0..n {
                let m = mask[i] as u32;
                if m == 0 {
                    continue;
                }
                let inv = 255 - m;
                let o = i * 4;
                out[o] = ((out[o] as u32 * inv + color[0] as u32 * m) / 255) as u8;
                out[o + 1] = ((out[o + 1] as u32 * inv + color[1] as u32 * m) / 255) as u8;
                out[o + 2] = ((out[o + 2] as u32 * inv + color[2] as u32 * m) / 255) as u8;
            }
        }
        Effect::AlphaErase { amount } => {
            for i in 0..n {
                let m = mask[i] as f32 / 255.0;
                if m == 0.0 {
                    continue;
                }
                let o = i * 4 + 3;
                let a = out[o] as f32;
                out[o] = (a * (1.0 - amount * m)).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{AdjustmentLayer, Document};
    use image::{ImageBuffer, Rgba};

    fn doc_red_2x2() -> Document {
        Document::new(ImageBuffer::from_pixel(2, 2, Rgba([255, 0, 0, 255])))
    }

    #[test]
    fn recolor_applies_only_through_mask() {
        let mut doc = doc_red_2x2();
        let mask = vec![255, 0, 0, 0];
        doc.layers.push(AdjustmentLayer {
            id: 1,
            name: "recolor".into(),
            visible: true,
            effect: Effect::Recolor { color: [0, 0, 255, 255] },
            mask,
        });
        let out = composite(&doc);
        let px = |i: usize| [out[i], out[i + 1], out[i + 2], out[i + 3]];
        assert_eq!(px(0), [0, 0, 255, 255]);
        assert_eq!(px(4), [255, 0, 0, 255]);
        assert_eq!(px(8), [255, 0, 0, 255]);
        assert_eq!(px(12), [255, 0, 0, 255]);
    }

    #[test]
    fn alpha_erase_full_mask_clears_alpha() {
        let mut doc = doc_red_2x2();
        doc.layers.push(AdjustmentLayer {
            id: 1,
            name: "erase".into(),
            visible: true,
            effect: Effect::AlphaErase { amount: 1.0 },
            mask: vec![255; 4],
        });
        let out = composite(&doc);
        for px in out.chunks_exact(4) {
            assert_eq!(px[3], 0);
        }
    }

    #[test]
    fn hidden_layer_is_skipped() {
        let mut doc = doc_red_2x2();
        doc.layers.push(AdjustmentLayer {
            id: 1,
            name: "hidden".into(),
            visible: false,
            effect: Effect::Recolor { color: [0, 255, 0, 255] },
            mask: vec![255; 4],
        });
        let out = composite(&doc);
        for px in out.chunks_exact(4) {
            assert_eq!(px, [255, 0, 0, 255]);
        }
    }
}
