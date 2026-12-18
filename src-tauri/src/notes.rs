//! 备忘录插件后端：本地 JSON 持久化的轻量笔记 CRUD

use crate::store::{new_id, now_ms, Note};
use crate::AppState;
use tauri::State;

fn sort_notes(notes: &mut [Note]) {
    notes.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
}

#[tauri::command]
pub fn notes_list(state: State<AppState>) -> Vec<Note> {
    let store = state.store.lock().unwrap();
    let mut notes = store.data.notes.clone();
    sort_notes(&mut notes);
    notes
}

#[tauri::command]
pub fn note_create(state: State<AppState>) -> Result<Note, String> {
    let mut store = state.store.lock().unwrap();
    let ts = now_ms();
    let note = Note {
        id: new_id(),
        title: String::new(),
        content: String::new(),
        pinned: false,
        created_at: ts,
        updated_at: ts,
    };
    store.data.notes.push(note.clone());
    store.save()?;
    Ok(note)
}

#[tauri::command]
pub fn note_update(state: State<AppState>, mut note: Note) -> Result<Note, String> {
    let mut store = state.store.lock().unwrap();
    note.updated_at = now_ms();
    let Some(existing) = store.data.notes.iter_mut().find(|n| n.id == note.id) else {
        return Err("备忘录不存在".to_string());
    };
    *existing = note.clone();
    store.save()?;
    Ok(note)
}

#[tauri::command]
pub fn note_delete(state: State<AppState>, id: String) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    store.data.notes.retain(|n| n.id != id);
    store.save()?;
    Ok(())
}

#[tauri::command]
pub fn note_set_pinned(state: State<AppState>, id: String, pinned: bool) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    if let Some(n) = store.data.notes.iter_mut().find(|n| n.id == id) {
        n.pinned = pinned;
        n.updated_at = now_ms();
        store.save()?;
    }
    Ok(())
}