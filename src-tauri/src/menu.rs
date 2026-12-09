//! The app menu bar (MaNotes, File, Edit, View, Note, Window) and the
//! menu bar status icon with quick actions and recent notes.

use crate::{db, AppState};
use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{AboutMetadata, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};

const TRAY_ID: &str = "manotes-tray";
const OPEN_NOTE_PREFIX: &str = "open-note:";
const RECENT_COUNT: usize = 5;

/// Actions the main window's UI performs. Everything else is handled here.
const FRONTEND_ACTIONS: &[&str] = &[
    "new-note",
    "new-folder",
    "find",
    "toggle-sidebar",
    "toggle-list",
    "theme-system",
    "theme-light",
    "theme-dark",
    "note-pin",
    "note-lock",
    "note-sticky",
    "note-delete",
];

fn item(app: &AppHandle, id: &str, text: &str, accel: Option<&str>) -> tauri::Result<tauri::menu::MenuItem<Wry>> {
    let mut b = MenuItemBuilder::with_id(id, text);
    if let Some(a) = accel {
        b = b.accelerator(a);
    }
    b.build(app)
}

pub fn build_app_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let about = AboutMetadata {
        name: Some("MaNotes".into()),
        comments: Some("A fast, private notes app".into()),
        ..Default::default()
    };
    let app_menu = SubmenuBuilder::new(app, "MaNotes")
        .about(Some(about))
        .separator()
        .item(&item(app, "lock-vault", "Lock Private Notes", Some("Ctrl+CmdOrCtrl+L"))?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let file = SubmenuBuilder::new(app, "File")
        .item(&item(app, "new-note", "New Note", Some("CmdOrCtrl+N"))?)
        .item(&item(app, "new-sticky", "New Sticky Note", Some("Shift+CmdOrCtrl+N"))?)
        .item(&item(app, "new-folder", "New Folder", Some("Alt+CmdOrCtrl+N"))?)
        .separator()
        .close_window()
        .build()?;

    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&item(app, "find", "Find…", Some("CmdOrCtrl+F"))?)
        .build()?;

    let theme = SubmenuBuilder::new(app, "Theme")
        .item(&item(app, "theme-system", "Match System", None)?)
        .item(&item(app, "theme-light", "Light", None)?)
        .item(&item(app, "theme-dark", "Dark", None)?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&item(app, "toggle-sidebar", "Toggle Sidebar", Some("CmdOrCtrl+Backslash"))?)
        .item(&item(app, "toggle-list", "Toggle Note List", Some("Shift+CmdOrCtrl+Backslash"))?)
        .separator()
        .item(&theme)
        .separator()
        .fullscreen()
        .build()?;

    let note = SubmenuBuilder::new(app, "Note")
        .item(&item(app, "note-pin", "Pin / Unpin", Some("Shift+CmdOrCtrl+P"))?)
        .item(&item(app, "note-lock", "Lock / Unlock Note", Some("Shift+CmdOrCtrl+L"))?)
        .item(&item(app, "note-sticky", "Open as Sticky", Some("Shift+CmdOrCtrl+T"))?)
        .separator()
        .item(&item(app, "note-delete", "Delete Note…", None)?)
        .build()?;

    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .separator()
        .item(&item(app, "open-main", "MaNotes", Some("CmdOrCtrl+0"))?)
        .separator()
        .bring_all_to_front()
        .build()?;

    MenuBuilder::new(app).items(&[&app_menu, &file, &edit, &view, &note, &window]).build()
}

// ---------- menu bar icon ----------

/// Recent notes shown in the tray menu, cached so we only rebuild it when they change.
static LAST_RECENT: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);

fn recent(app: &AppHandle) -> Vec<(String, String)> {
    let state = app.state::<AppState>();
    let Ok(conn) = state.db.lock() else { return Vec::new() };
    db::recent_notes(&conn, RECENT_COUNT).unwrap_or_default()
}

fn truncate(title: &str, max: usize) -> String {
    if title.chars().count() <= max {
        title.to_string()
    } else {
        format!("{}…", title.chars().take(max - 1).collect::<String>())
    }
}

fn build_tray_menu(app: &AppHandle, recent: &[(String, String)]) -> tauri::Result<Menu<Wry>> {
    let mut b = MenuBuilder::new(app)
        .item(&item(app, "new-note", "New Note", None)?)
        .item(&item(app, "new-sticky", "New Sticky Note", None)?)
        .separator();
    if !recent.is_empty() {
        b = b.item(&MenuItemBuilder::new("Recent").enabled(false).build(app)?);
        for (id, title) in recent {
            b = b.item(&item(app, &format!("{OPEN_NOTE_PREFIX}{id}"), &truncate(title, 40), None)?);
        }
        b = b.separator();
    }
    b.item(&item(app, "open-main", "Open MaNotes", None)?)
        .item(&item(app, "lock-vault", "Lock Private Notes", None)?)
        .separator()
        .item(&item(app, "quit", "Quit MaNotes", None)?)
        .build()
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let list = recent(app);
    let menu = build_tray_menu(app, &list)?;
    *LAST_RECENT.lock().unwrap() = Some(list);
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray-template.png"))?)
        .tooltip("MaNotes")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| handle(app, event.id().as_ref()))
        .build(app)?;
    Ok(())
}

/// Call after notes change; rebuilds the tray menu only if the recent list changed.
pub fn refresh_tray(app: &AppHandle) {
    let list = recent(app);
    {
        let mut last = LAST_RECENT.lock().unwrap();
        if last.as_ref() == Some(&list) {
            return;
        }
        *last = Some(list.clone());
    }
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_tray_menu(app, &list)) {
        let _ = tray.set_menu(Some(menu));
    }
}

// ---------- actions ----------

fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

pub fn handle(app: &AppHandle, id: &str) {
    if let Some(note_id) = id.strip_prefix(OPEN_NOTE_PREFIX) {
        show_main(app);
        let _ = app.emit_to("main", "open-note", note_id.to_string());
        return;
    }
    match id {
        "open-main" => show_main(app),
        "quit" => app.exit(0),
        "new-sticky" => {
            if let Err(e) = crate::create_sticky(app) {
                eprintln!("new sticky failed: {e}");
            }
        }
        "lock-vault" => crate::private::lock(app),
        _ if FRONTEND_ACTIONS.contains(&id) => {
            // These act on the main window's UI, so make sure it's visible.
            show_main(app);
            let _ = app.emit_to("main", "menu-action", id.to_string());
        }
        _ => {}
    }
}
