//! Document model: layer stack, effects, masks, and command-based undo/redo.
//! This module owns the shared types that [`compositing`] and [`ipc`] depend on.

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

pub type LayerId = u64;

/// A pixel operation bound to a mask. Serialized across IPC for parameters only.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "params")]
pub enum Effect {
    /// Replace the RGB of masked pixels with `color` (alpha unchanged).
    /// `color` is `[R, G, B, A]`.
    Recolor { color: [u8; 4] },
    /// Reduce the alpha of masked pixels by `amount` (0.0 = none, 1.0 = fully erase).
    AlphaErase { amount: f32 },
}

/// Lightweight layer metadata for the frontend (NO mask bytes — those stay in Rust).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerMeta {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    pub effect: Effect,
}

impl LayerMeta {
    pub fn from_layer(l: &AdjustmentLayer) -> Self {
        Self {
            id: l.id,
            name: l.name.clone(),
            visible: l.visible,
            effect: l.effect.clone(),
        }
    }
}

/// A full adjustment layer: metadata + grayscale mask. Lives only in Rust.
/// `mask` length MUST equal `base.width() * base.height()`.
#[derive(Debug, Clone)]
pub struct AdjustmentLayer {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    pub effect: Effect,
    pub mask: Vec<u8>,
}

/// Self-contained mutation: each variant carries enough data to apply forward AND
/// invert without external state, so undo/redo are pure functions of the command.
/// (Do NOT "simplify" by dropping stored fields — they exist to make `invert()` work.)
#[derive(Debug, Clone)]
pub enum Command {
    AddLayer { layer: AdjustmentLayer, index: usize },
    RemoveLayer { layer: AdjustmentLayer, index: usize },
    UpdateLayer { id: LayerId, old: Effect, new: Effect },
    Reorder { from: usize, to: usize },
    ToggleVisibility { id: LayerId, old: bool, new: bool },
}

impl Command {
    pub fn apply(&self, doc: &mut Document) {
        match self {
            Command::AddLayer { layer, index } => {
                let idx = (*index).min(doc.layers.len());
                doc.layers.insert(idx, layer.clone());
            }
            Command::RemoveLayer { index, .. } => {
                if *index < doc.layers.len() {
                    doc.layers.remove(*index);
                }
            }
            Command::UpdateLayer { id, new, .. } => {
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id == *id) {
                    l.effect = new.clone();
                }
            }
            Command::Reorder { from, to } => {
                if *from < doc.layers.len() && *to < doc.layers.len() {
                    doc.layers.swap(*from, *to);
                }
            }
            Command::ToggleVisibility { id, new, .. } => {
                if let Some(l) = doc.layers.iter_mut().find(|l| l.id == *id) {
                    l.visible = *new;
                }
            }
        }
    }

    pub fn invert(&self) -> Self {
        match self {
            Command::AddLayer { layer, index } => Command::RemoveLayer {
                layer: layer.clone(),
                index: *index,
            },
            Command::RemoveLayer { layer, index } => Command::AddLayer {
                layer: layer.clone(),
                index: *index,
            },
            Command::UpdateLayer { id, old, new } => Command::UpdateLayer {
                id: *id,
                old: new.clone(),
                new: old.clone(),
            },
            Command::Reorder { from, to } => Command::Reorder {
                from: *to,
                to: *from,
            },
            Command::ToggleVisibility { id, old, new } => Command::ToggleVisibility {
                id: *id,
                old: *new,
                new: *old,
            },
        }
    }
}

/// The document: a read-only base image plus an ordered stack of adjustment layers,
/// with undo/redo command stacks.
pub struct Document {
    pub base: RgbaImage,
    pub layers: Vec<AdjustmentLayer>,
    pub undo: Vec<Command>,
    pub redo: Vec<Command>,
    pub next_id: LayerId,
    pub active_layer: Option<LayerId>,
    /// Live selection mask; NOT undoable. Set by flood-fill, consumed & cleared by apply_effect.
    pub live_selection: Option<Vec<u8>>,
}

impl Document {
    pub fn new(base: RgbaImage) -> Self {
        Self {
            base,
            layers: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 1,
            active_layer: None,
            live_selection: None,
        }
    }

    pub fn width(&self) -> u32 {
        self.base.width()
    }

    pub fn height(&self) -> u32 {
        self.base.height()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn layer_meta(&self) -> Vec<LayerMeta> {
        self.layers.iter().map(LayerMeta::from_layer).collect()
    }

    /// Allocate the next unique layer id.
    pub fn alloc_id(&mut self) -> LayerId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn push_command(&mut self, cmd: Command) {
        cmd.apply(self);
        self.undo.push(cmd);
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(cmd) => {
                cmd.invert().apply(self);
                self.redo.push(cmd);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(cmd) => {
                cmd.apply(self);
                self.undo.push(cmd);
                true
            }
            None => false,
        }
    }

    pub fn cache_key(layer: &AdjustmentLayer) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        if let Ok(s) = serde_json::to_string(&layer.effect) {
            s.hash(&mut hasher);
        }
        layer.mask.hash(&mut hasher);
        hasher.finish()
    }

    pub fn commit_selection(&mut self, mask: Vec<u8>, effect: Effect) -> LayerId {
        let id = self.alloc_id();
        let name = match &effect {
            Effect::Recolor { .. } => "Recolor",
            Effect::AlphaErase { .. } => "Alpha Erase",
        }
        .to_string();
        let layer = AdjustmentLayer {
            id,
            name,
            visible: true,
            effect,
            mask,
        };
        let index = self.layers.len();
        self.push_command(Command::AddLayer { layer, index });
        self.active_layer = Some(id);
        self.live_selection = None;
        id
    }
}

/// Tauri-managed application state holding the active document (None until opened).
pub struct DocumentState(pub Mutex<Option<Document>>);

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    fn doc_2x2() -> Document {
        let base: image::RgbaImage =
            ImageBuffer::from_pixel(2, 2, Rgba([255, 0, 0, 255]));
        Document::new(base)
    }

    fn full_mask(w: u32, h: u32) -> Vec<u8> {
        vec![255; (w * h) as usize]
    }

    #[test]
    fn add_undo_redo_roundtrip() {
        let mut doc = doc_2x2();
        let layer = AdjustmentLayer {
            id: 1,
            name: "l1".into(),
            visible: true,
            effect: Effect::Recolor { color: [0, 0, 255, 255] },
            mask: full_mask(2, 2),
        };
        doc.push_command(Command::AddLayer { layer, index: 0 });
        assert_eq!(doc.layers.len(), 1);
        assert!(doc.can_undo());
        assert!(!doc.can_redo());

        assert!(doc.undo());
        assert!(doc.layers.is_empty());
        assert!(!doc.can_undo());
        assert!(doc.can_redo());

        assert!(doc.redo());
        assert_eq!(doc.layers.len(), 1);
        assert!(doc.can_undo());
        assert!(!doc.can_redo());
    }

    #[test]
    fn new_edit_clears_redo() {
        let mut doc = doc_2x2();
        doc.push_command(Command::AddLayer {
            layer: AdjustmentLayer {
                id: 1,
                name: "a".into(),
                visible: true,
                effect: Effect::AlphaErase { amount: 1.0 },
                mask: full_mask(2, 2),
            },
            index: 0,
        });
        doc.undo();
        assert!(doc.can_redo());
        doc.push_command(Command::AddLayer {
            layer: AdjustmentLayer {
                id: 2,
                name: "b".into(),
                visible: true,
                effect: Effect::AlphaErase { amount: 0.5 },
                mask: full_mask(2, 2),
            },
            index: 0,
        });
        assert!(!doc.can_redo());
    }

    #[test]
    fn double_invert_is_identity() {
        let layer = AdjustmentLayer {
            id: 1,
            name: "x".into(),
            visible: true,
            effect: Effect::Recolor { color: [1, 2, 3, 4] },
            mask: vec![1, 2, 3, 4],
        };
        let cases = vec![
            Command::AddLayer { layer: layer.clone(), index: 2 },
            Command::RemoveLayer { layer: layer.clone(), index: 2 },
            Command::UpdateLayer {
                id: 1,
                old: Effect::Recolor { color: [1, 1, 1, 1] },
                new: Effect::AlphaErase { amount: 0.25 },
            },
            Command::Reorder { from: 0, to: 3 },
            Command::ToggleVisibility { id: 1, old: false, new: true },
        ];
        for c in cases {
            let round = c.invert().invert();
            assert_eq!(format!("{:?}", c), format!("{:?}", round));
        }
    }
}
