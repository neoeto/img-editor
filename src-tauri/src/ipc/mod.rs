use crate::compositing;
use crate::doc::{self, DocumentState, Effect, LayerId, LayerMeta};
use crate::io::{self, ExportFormat};
use crate::selection::{self, CombineMode};
use image::RgbaImage;
use serde::Serialize;
use std::path::PathBuf;
use tauri::ipc::Response;
use tauri::State;

fn composite_response(rgba: Vec<u8>, w: u32, h: u32) -> Response {
    let mut bytes = rgba;
    bytes.extend_from_slice(&w.to_le_bytes());
    bytes.extend_from_slice(&h.to_le_bytes());
    Response::new(bytes)
}

fn composite_of(doc: &doc::Document) -> (Vec<u8>, u32, u32) {
    let w = doc.width();
    let h = doc.height();
    (compositing::composite(doc), w, h)
}

#[derive(Serialize)]
pub struct StateSnapshot {
    pub width: u32,
    pub height: u32,
    pub layers: Vec<LayerMeta>,
    pub active_layer: Option<LayerId>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub has_live_selection: bool,
}

impl Default for StateSnapshot {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            layers: vec![],
            active_layer: None,
            can_undo: false,
            can_redo: false,
            has_live_selection: false,
        }
    }
}

#[tauri::command]
pub fn open_image(path: String, state: State<'_, DocumentState>) -> Result<Response, String> {
    let base = io::load_image(&PathBuf::from(&path))?;
    let opened = doc::Document::new(base);
    let (rgba, w, h) = composite_of(&opened);
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    *guard = Some(opened);
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn get_state(state: State<'_, DocumentState>) -> Result<StateSnapshot, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    match guard.as_ref() {
        None => Ok(StateSnapshot::default()),
        Some(doc) => Ok(StateSnapshot {
            width: doc.width(),
            height: doc.height(),
            layers: doc.layer_meta(),
            active_layer: doc.active_layer,
            can_undo: doc.can_undo(),
            can_redo: doc.can_redo(),
            has_live_selection: doc.live_selection.is_some(),
        }),
    }
}

#[tauri::command]
pub fn flood_fill(
    seed_x: u32,
    seed_y: u32,
    tolerance: i32,
    feather_radius: u32,
    mode: CombineMode,
    state: State<'_, DocumentState>,
) -> Result<Vec<Vec<[f32; 2]>>, String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_mut().ok_or("no document open")?;
    let (w, h) = (doc.width(), doc.height());
    let base = doc.base.as_raw().clone();
    let (mut new_mask, _) =
        selection::scanline_flood_fill(&base, w, h, (seed_x, seed_y), tolerance);
    selection::feather(&mut new_mask, w, h, feather_radius);

    let combined = match doc.live_selection.take() {
        Some(mut prev) => {
            selection::combine(&mut prev, &new_mask, mode);
            prev
        }
        None => new_mask,
    };
    let polylines = selection::contour(&combined, w, h, 128);
    doc.live_selection = Some(combined);
    Ok(polylines)
}

#[tauri::command]
pub fn get_selection_mask(state: State<'_, DocumentState>) -> Result<Response, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("no document open")?;
    let (w, h) = (doc.width(), doc.height());
    let mask = doc
        .live_selection
        .clone()
        .unwrap_or_else(|| vec![0u8; (w * h) as usize]);
    Ok(composite_response(mask, w, h))
}

#[tauri::command]
pub fn deselect(state: State<'_, DocumentState>) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(doc) = guard.as_mut() {
        doc.live_selection = None;
    }
    Ok(())
}

#[tauri::command]
pub fn apply_effect(effect: Effect, state: State<'_, DocumentState>) -> Result<Response, String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_mut().ok_or("no document open")?;
    let mask = doc
        .live_selection
        .clone()
        .ok_or("no active selection; click the image to select first")?;
    doc.commit_selection(mask, effect);
    let (rgba, w, h) = composite_of(doc);
    Ok(composite_response(rgba, w, h))
}

fn with_layer_mutation<R>(
    state: State<'_, DocumentState>,
    mutate: impl FnOnce(&mut doc::Document) -> R,
) -> Result<(R, Vec<u8>, u32, u32), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_mut().ok_or("no document open")?;
    let out = mutate(doc);
    let (rgba, w, h) = composite_of(doc);
    Ok((out, rgba, w, h))
}

#[tauri::command]
pub fn toggle_layer_visibility(
    id: LayerId,
    state: State<'_, DocumentState>,
) -> Result<Response, String> {
    let (_, rgba, w, h) = with_layer_mutation(state, |doc| {
        if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
            let old = layer.visible;
            let new = !old;
            doc.push_command(doc::Command::ToggleVisibility { id, old, new });
        }
    })?;
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn delete_layer(id: LayerId, state: State<'_, DocumentState>) -> Result<Response, String> {
    let (_, rgba, w, h) = with_layer_mutation(state, |doc| {
        if let Some(pos) = doc.layers.iter().position(|l| l.id == id) {
            let layer = doc.layers.remove(pos);
            doc.push_command(doc::Command::RemoveLayer { layer, index: pos });
        }
    })?;
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn reorder_layer(
    from: usize,
    to: usize,
    state: State<'_, DocumentState>,
) -> Result<Response, String> {
    let (_, rgba, w, h) = with_layer_mutation(state, |doc| {
        if from < doc.layers.len() && to < doc.layers.len() {
            doc.push_command(doc::Command::Reorder { from, to });
        }
    })?;
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn select_active_layer(id: LayerId, state: State<'_, DocumentState>) -> Result<(), String> {
    let mut guard = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(doc) = guard.as_mut() {
        doc.active_layer = Some(id);
    }
    Ok(())
}

#[tauri::command]
pub fn update_layer_params(
    id: LayerId,
    effect: Effect,
    state: State<'_, DocumentState>,
) -> Result<Response, String> {
    let (_, rgba, w, h) = with_layer_mutation(state, |doc| {
        if let Some(layer) = doc.layers.iter().find(|l| l.id == id) {
            let old = layer.effect.clone();
            doc.push_command(doc::Command::UpdateLayer { id, old, new: effect });
        }
    })?;
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn undo(state: State<'_, DocumentState>) -> Result<Response, String> {
    let (_, rgba, w, h) = with_layer_mutation(state, |doc| {
        doc.undo();
    })?;
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn redo(state: State<'_, DocumentState>) -> Result<Response, String> {
    let (_, rgba, w, h) = with_layer_mutation(state, |doc| {
        doc.redo();
    })?;
    Ok(composite_response(rgba, w, h))
}

#[tauri::command]
pub fn has_transparency(state: State<'_, DocumentState>) -> Result<bool, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    match guard.as_ref() {
        None => Ok(false),
        Some(doc) => {
            let rgba = compositing::composite(doc);
            Ok(io::has_transparent_pixels(&rgba))
        }
    }
}

#[tauri::command]
pub fn export_image(
    format: ExportFormat,
    path: String,
    state: State<'_, DocumentState>,
) -> Result<(), String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let doc = guard.as_ref().ok_or("no document open")?;
    let w = doc.width();
    let h = doc.height();
    let rgba_flat = compositing::composite(doc);
    let rgba = RgbaImage::from_raw(w, h, rgba_flat)
        .ok_or_else(|| "composite buffer did not match dimensions".to_string())?;
    let bytes = io::encode_composite(&rgba, format, [255, 255, 255, 255])?;
    std::fs::write(&path, bytes).map_err(|e| format!("failed to write export: {e}"))?;
    Ok(())
}
