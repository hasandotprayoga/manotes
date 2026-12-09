mod db;
mod menu;
mod private;
mod vault;

use db::{Folder, Note, NoteSummary, Scope};
use rusqlite::Connection;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent,
};

pub(crate) struct AppState {
    db: Mutex<Connection>,
    /// Unlock state for private notes. Lock order: always `db` before `vault`.
    vault: Mutex<vault::Session>,
}

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

const STICKY_PREFIX: &str = "sticky-";
const STICKY_COLORS: [&str; 6] = ["yellow", "pink", "blue", "green", "purple", "orange"];

/// Broadcast to every window so the list, editor and stickies stay in sync.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct NoteChanged {
    id: String,
    origin: String,
    deleted: bool,
}

pub(crate) fn notify(app: &AppHandle, id: &str, origin: &str, deleted: bool) {
    let _ = app.emit(
        "note-changed",
        NoteChanged { id: id.to_string(), origin: origin.to_string(), deleted },
    );
    menu::refresh_tray(app);
}

fn notify_folders(app: &AppHandle) {
    let _ = app.emit("folders-changed", ());
}

// ---------- sticky windows ----------

fn open_sticky_window(app: &AppHandle, id: &str) -> CmdResult<()> {
    let label = format!("{STICKY_PREFIX}{id}");
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }
    let bounds = {
        let state = app.state::<AppState>();
        let conn = state.db.lock().map_err(err)?;
        db::sticky_bounds(&conn, id).map_err(err)?
    };

    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("MaNotes Sticky")
        .inner_size(bounds.w, bounds.h)
        .min_inner_size(280.0, 220.0)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true);
    if let (Some(x), Some(y)) = (bounds.x, bounds.y) {
        builder = builder.position(x, y);
    }
    let win = builder.build().map_err(err)?;

    // Remember where the user puts and how they size each sticky.
    let handle = app.clone();
    let note_id = id.to_string();
    let label_for_events = label.clone();
    win.on_window_event(move |event| {
        let Some(w) = handle.get_webview_window(&label_for_events) else { return };
        let scale = w.scale_factor().unwrap_or(1.0);
        let state = handle.state::<AppState>();
        let Ok(conn) = state.db.lock() else { return };
        match event {
            WindowEvent::Moved(p) => {
                let p = p.to_logical::<f64>(scale);
                let _ = db::save_sticky_position(&conn, &note_id, p.x, p.y);
            }
            WindowEvent::Resized(s) => {
                let s = s.to_logical::<f64>(scale);
                if s.width > 0.0 && s.height > 0.0 {
                    let _ = db::save_sticky_size(&conn, &note_id, s.width, s.height);
                }
            }
            _ => {}
        }
    });
    Ok(())
}

pub(crate) fn close_sticky_window(app: &AppHandle, id: &str) {
    if let Some(win) = app.get_webview_window(&format!("{STICKY_PREFIX}{id}")) {
        let _ = win.destroy();
    }
}

// ---------- commands: notes ----------

#[tauri::command]
fn list_notes(state: State<AppState>, scope: String, query: Option<String>) -> CmdResult<Vec<NoteSummary>> {
    let scope = match scope.as_str() {
        "all" => Scope::All,
        "stickies" => Scope::Stickies,
        id => Scope::Folder(id.to_string()),
    };
    let conn = state.db.lock().map_err(err)?;
    let mut rows = db::list_notes(&conn, &scope, query.as_deref()).map_err(err)?;
    let session = state.vault.lock().map_err(err)?;
    for row in rows.iter_mut().filter(|r| r.locked) {
        private::reveal_summary(&session, row);
    }
    Ok(rows)
}

#[tauri::command]
fn get_note(state: State<AppState>, id: String) -> CmdResult<Option<Note>> {
    let conn = state.db.lock().map_err(err)?;
    let mut note = db::get_note(&conn, &id).map_err(err)?;
    if let Some(n) = note.as_mut().filter(|n| n.locked) {
        let mut session = state.vault.lock().map_err(err)?;
        private::reveal_note(&mut session, n)?;
    }
    Ok(note)
}

#[tauri::command]
fn create_note(app: AppHandle, window: Window, state: State<AppState>, folder_id: Option<String>) -> CmdResult<Note> {
    let note = {
        let conn = state.db.lock().map_err(err)?;
        let id = db::create_note(&conn, folder_id.as_deref(), false).map_err(err)?;
        db::get_note(&conn, &id).map_err(err)?.ok_or("note vanished")?
    };
    notify(&app, &note.id, window.label(), false);
    notify_folders(&app);
    Ok(note)
}

#[tauri::command]
fn update_note(
    app: AppHandle,
    window: Window,
    state: State<AppState>,
    id: String,
    title: String,
    content: String,
    plain: String,
) -> CmdResult<Option<NoteSummary>> {
    let summary = {
        let conn = state.db.lock().map_err(err)?;
        if db::is_locked(&conn, &id).map_err(err)? {
            // Private note: only ever written encrypted.
            let mut session = state.vault.lock().map_err(err)?;
            let key = session.key().ok_or("Private notes are locked")?;
            let payload = db::PrivatePayload { title, content, plain };
            let cipher = private::seal(key, &payload)?;
            db::update_locked_note(&conn, &id, &cipher).map_err(err)?;
            let mut s = db::get_summary(&conn, &id).map_err(err)?;
            if let Some(s) = s.as_mut() {
                private::reveal_summary(&session, s);
            }
            s
        } else {
            db::update_note(&conn, &id, &title, &content, &plain).map_err(err)?;
            db::get_summary(&conn, &id).map_err(err)?
        }
    };
    notify(&app, &id, window.label(), false);
    Ok(summary)
}

#[tauri::command]
fn delete_note(app: AppHandle, window: Window, state: State<AppState>, id: String) -> CmdResult<()> {
    {
        let conn = state.db.lock().map_err(err)?;
        db::delete_note(&conn, &id).map_err(err)?;
    }
    close_sticky_window(&app, &id);
    notify(&app, &id, window.label(), true);
    notify_folders(&app);
    Ok(())
}

/// Called when a note stops being the active one.
#[tauri::command]
fn discard_if_empty(app: AppHandle, window: Window, state: State<AppState>, id: String) -> CmdResult<bool> {
    let deleted = {
        let conn = state.db.lock().map_err(err)?;
        db::discard_if_empty(&conn, &id).map_err(err)?
    };
    if deleted {
        notify(&app, &id, window.label(), true);
        notify_folders(&app);
    }
    Ok(deleted)
}

/// Clean up empty notes left over from earlier sessions.
#[tauri::command]
fn purge_empty_notes(app: AppHandle, window: Window, state: State<AppState>) -> CmdResult<usize> {
    let ids = {
        let conn = state.db.lock().map_err(err)?;
        db::purge_empty(&conn).map_err(err)?
    };
    for id in &ids {
        notify(&app, id, window.label(), true);
    }
    if !ids.is_empty() {
        notify_folders(&app);
    }
    Ok(ids.len())
}

#[tauri::command]
fn set_pinned(app: AppHandle, window: Window, state: State<AppState>, id: String, pinned: bool) -> CmdResult<()> {
    {
        let conn = state.db.lock().map_err(err)?;
        db::set_flag(&conn, &id, "pinned", pinned).map_err(err)?;
    }
    notify(&app, &id, window.label(), false);
    Ok(())
}

#[tauri::command]
fn move_note(app: AppHandle, window: Window, state: State<AppState>, id: String, folder_id: Option<String>) -> CmdResult<()> {
    {
        let conn = state.db.lock().map_err(err)?;
        db::move_note(&conn, &id, folder_id.as_deref()).map_err(err)?;
    }
    notify(&app, &id, window.label(), false);
    notify_folders(&app);
    Ok(())
}

// ---------- commands: stickies ----------

#[tauri::command]
async fn set_sticky(app: AppHandle, window: Window, state: State<'_, AppState>, id: String, sticky: bool) -> CmdResult<()> {
    {
        let conn = state.db.lock().map_err(err)?;
        if sticky && db::is_locked(&conn, &id).map_err(err)? {
            return Err("Private notes can’t be stickies".into());
        }
        db::set_flag(&conn, &id, "sticky", sticky).map_err(err)?;
    }
    // Closing an empty sticky from its own window throws the note away.
    // (From the main window the note stays open in the editor, so keep it.)
    let discarded = if !sticky && window.label().starts_with(STICKY_PREFIX) {
        let conn = state.db.lock().map_err(err)?;
        db::discard_if_empty(&conn, &id).map_err(err)?
    } else {
        false
    };
    if sticky {
        open_sticky_window(&app, &id)?;
    } else {
        close_sticky_window(&app, &id);
    }
    notify(&app, &id, window.label(), discarded);
    Ok(())
}

#[tauri::command]
async fn new_sticky(app: AppHandle) -> CmdResult<String> {
    create_sticky(&app)
}

/// Create an empty note and open it as a floating sticky.
pub(crate) fn create_sticky(app: &AppHandle) -> CmdResult<String> {
    let id = {
        let state = app.state::<AppState>();
        let conn = state.db.lock().map_err(err)?;
        db::create_note(&conn, None, true).map_err(err)?
    };
    open_sticky_window(app, &id)?;
    notify(app, &id, "", false);
    Ok(id)
}

#[tauri::command]
fn set_sticky_color(app: AppHandle, window: Window, state: State<AppState>, id: String, color: String) -> CmdResult<()> {
    if !STICKY_COLORS.contains(&color.as_str()) {
        return Err(format!("unknown sticky color: {color}"));
    }
    {
        let conn = state.db.lock().map_err(err)?;
        db::set_sticky_color(&conn, &id, &color).map_err(err)?;
    }
    notify(&app, &id, window.label(), false);
    Ok(())
}

#[tauri::command]
async fn show_main(app: AppHandle, note_id: Option<String>) -> CmdResult<()> {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
    if let Some(id) = note_id {
        let _ = app.emit_to("main", "open-note", id);
    }
    Ok(())
}

// ---------- commands: folders ----------

#[tauri::command]
fn list_folders(state: State<AppState>) -> CmdResult<Vec<Folder>> {
    let conn = state.db.lock().map_err(err)?;
    db::list_folders(&conn).map_err(err)
}

#[tauri::command]
fn create_folder(app: AppHandle, state: State<AppState>, name: String) -> CmdResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("folder name is empty".into());
    }
    let id = {
        let conn = state.db.lock().map_err(err)?;
        db::create_folder(&conn, name).map_err(err)?
    };
    notify_folders(&app);
    Ok(id)
}

#[tauri::command]
fn rename_folder(app: AppHandle, state: State<AppState>, id: String, name: String) -> CmdResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err("folder name is empty".into());
    }
    {
        let conn = state.db.lock().map_err(err)?;
        db::rename_folder(&conn, &id, name).map_err(err)?;
    }
    notify_folders(&app);
    Ok(())
}

#[tauri::command]
fn delete_folder(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<()> {
    {
        let conn = state.db.lock().map_err(err)?;
        db::delete_folder(&conn, &id).map_err(err)?;
    }
    notify_folders(&app);
    let _ = app.emit("note-changed", NoteChanged { id: String::new(), origin: String::new(), deleted: false });
    Ok(())
}

/// The app used to be called "Catatan" (id `app.catatan.desktop`). On first run
/// under the new name, copy its database over. The old folder is left untouched
/// as a backup.
fn copy_legacy_data(dir: &std::path::Path, db_path: &std::path::Path) {
    if db_path.exists() {
        return;
    }
    let Some(legacy_dir) = dir.parent().map(|p| p.join("app.catatan.desktop")) else { return };
    let legacy_db = legacy_dir.join("catatan.db");
    if !legacy_db.exists() {
        return;
    }
    // The WAL holds recent writes; it must travel with the main file under the matching name.
    let wal = legacy_dir.join("catatan.db-wal");
    let new_wal = db_path.with_file_name("manotes.db-wal");
    let copied = std::fs::copy(&legacy_db, db_path)
        .and_then(|_| if wal.exists() { std::fs::copy(&wal, &new_wal).map(|_| ()) } else { Ok(()) });
    if copied.is_err() {
        // Never start half-migrated: fall back to an empty database rather than a broken one.
        let _ = std::fs::remove_file(db_path);
        let _ = std::fs::remove_file(&new_wal);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db_path = dir.join("manotes.db");
            copy_legacy_data(&dir, &db_path);
            let conn = db::open(&db_path)?;
            let stickies = db::open_sticky_ids(&conn)?;
            app.manage(AppState { db: Mutex::new(conn), vault: Mutex::new(vault::Session::default()) });
            private::start_auto_lock(app.handle().clone());

            let handle = app.handle().clone();
            app.set_menu(menu::build_app_menu(&handle)?)?;
            menu::setup_tray(&handle)?;
            for id in stickies {
                let _ = open_sticky_window(&handle, &id);
            }
            Ok(())
        })
        .on_menu_event(|app, event| menu::handle(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            // Closing the main window hides it, so stickies keep the app alive
            // and clicking the Dock icon brings the main window back.
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_notes,
            get_note,
            create_note,
            update_note,
            delete_note,
            discard_if_empty,
            purge_empty_notes,
            set_pinned,
            move_note,
            set_sticky,
            new_sticky,
            set_sticky_color,
            show_main,
            list_folders,
            create_folder,
            rename_folder,
            delete_folder,
            private::vault_status,
            private::setup_vault,
            private::unlock_vault_system,
            private::unlock_vault_pin,
            private::lock_vault,
            private::set_vault_pin,
            private::set_note_private,
        ])
        .build(tauri::generate_context!())
        .expect("error while building MaNotes");

    app.run(|app, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.show();
                let _ = main.set_focus();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app, event);
    });
}
