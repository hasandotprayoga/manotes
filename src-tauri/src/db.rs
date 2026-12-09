use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub note_count: i64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub id: String,
    pub folder_id: Option<String>,
    pub title: String,
    pub snippet: String,
    pub pinned: bool,
    pub sticky: bool,
    pub sticky_color: String,
    pub updated_at: i64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub folder_id: Option<String>,
    pub title: String,
    pub content: String,
    pub pinned: bool,
    pub sticky: bool,
    pub sticky_color: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Roomy enough for the block editor (title, "/" menu, drag handles).
pub const STICKY_DEFAULT_W: f64 = 380.0;
pub const STICKY_DEFAULT_H: f64 = 440.0;

#[derive(Clone, Copy)]
pub struct StickyBounds {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub w: f64,
    pub h: f64,
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS folders (
            id          TEXT PRIMARY KEY,
            name        TEXT NOT NULL,
            created_at  INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS notes (
            id            TEXT PRIMARY KEY,
            folder_id     TEXT REFERENCES folders(id) ON DELETE SET NULL,
            title         TEXT NOT NULL DEFAULT '',
            content       TEXT NOT NULL DEFAULT '',
            plain         TEXT NOT NULL DEFAULT '',
            pinned        INTEGER NOT NULL DEFAULT 0,
            sticky        INTEGER NOT NULL DEFAULT 0,
            sticky_color  TEXT NOT NULL DEFAULT 'yellow',
            sticky_x      REAL,
            sticky_y      REAL,
            sticky_w      REAL NOT NULL DEFAULT 280,
            sticky_h      REAL NOT NULL DEFAULT 280,
            created_at    INTEGER NOT NULL,
            updated_at    INTEGER NOT NULL
        );

        CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
            title, plain,
            content = 'notes', content_rowid = 'rowid',
            tokenize = 'unicode61 remove_diacritics 2'
        );

        CREATE TRIGGER IF NOT EXISTS notes_ai AFTER INSERT ON notes BEGIN
            INSERT INTO notes_fts(rowid, title, plain) VALUES (new.rowid, new.title, new.plain);
        END;
        CREATE TRIGGER IF NOT EXISTS notes_ad AFTER DELETE ON notes BEGIN
            INSERT INTO notes_fts(notes_fts, rowid, title, plain) VALUES ('delete', old.rowid, old.title, old.plain);
        END;
        CREATE TRIGGER IF NOT EXISTS notes_au AFTER UPDATE OF title, plain ON notes BEGIN
            INSERT INTO notes_fts(notes_fts, rowid, title, plain) VALUES ('delete', old.rowid, old.title, old.plain);
            INSERT INTO notes_fts(rowid, title, plain) VALUES (new.rowid, new.title, new.plain);
        END;
        "#,
    )?;
    Ok(conn)
}

/// Turns free text into a safe FTS5 prefix query: `foo bar` -> `"foo"* "bar"*`.
fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

/// Preview text for the list: everything after the title line.
fn snippet_of(plain: &str) -> String {
    let mut lines = plain.lines().skip_while(|l| l.trim().is_empty());
    lines.next(); // title
    let rest: Vec<&str> = lines.collect();
    let flat: String = rest.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(140).collect()
}

fn summary_from_row(row: &Row) -> rusqlite::Result<NoteSummary> {
    let plain: String = row.get(3)?;
    Ok(NoteSummary {
        id: row.get(0)?,
        folder_id: row.get(1)?,
        title: row.get(2)?,
        snippet: snippet_of(&plain),
        pinned: row.get::<_, i64>(4)? != 0,
        sticky: row.get::<_, i64>(5)? != 0,
        sticky_color: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

const SUMMARY_COLS: &str =
    "n.id, n.folder_id, n.title, n.plain, n.pinned, n.sticky, n.sticky_color, n.updated_at";

pub enum Scope {
    All,
    Stickies,
    Folder(String),
}

pub fn list_notes(conn: &Connection, scope: &Scope, query: Option<&str>) -> rusqlite::Result<Vec<NoteSummary>> {
    let mut sql = format!("SELECT {SUMMARY_COLS} FROM notes n");
    let mut args: Vec<String> = Vec::new();
    let mut wheres: Vec<String> = Vec::new();

    if let Some(q) = query.and_then(fts_query) {
        sql.push_str(" JOIN notes_fts f ON f.rowid = n.rowid");
        wheres.push("notes_fts MATCH ?".into());
        args.push(q);
    }
    match scope {
        Scope::All => {}
        Scope::Stickies => wheres.push("n.sticky = 1".into()),
        Scope::Folder(id) => {
            wheres.push("n.folder_id = ?".into());
            args.push(id.clone());
        }
    }
    if !wheres.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&wheres.join(" AND "));
    }
    sql.push_str(" ORDER BY n.pinned DESC, n.updated_at DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), summary_from_row)?;
    rows.collect()
}

pub fn get_note(conn: &Connection, id: &str) -> rusqlite::Result<Option<Note>> {
    conn.query_row(
        "SELECT id, folder_id, title, content, pinned, sticky, sticky_color, created_at, updated_at
         FROM notes WHERE id = ?",
        [id],
        |r| {
            Ok(Note {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                pinned: r.get::<_, i64>(4)? != 0,
                sticky: r.get::<_, i64>(5)? != 0,
                sticky_color: r.get(6)?,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            })
        },
    )
    .optional()
}

pub fn get_summary(conn: &Connection, id: &str) -> rusqlite::Result<Option<NoteSummary>> {
    conn.query_row(
        &format!("SELECT {SUMMARY_COLS} FROM notes n WHERE n.id = ?"),
        [id],
        summary_from_row,
    )
    .optional()
}

pub fn create_note(conn: &Connection, folder_id: Option<&str>, sticky: bool) -> rusqlite::Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_ms();
    conn.execute(
        "INSERT INTO notes (id, folder_id, sticky, sticky_w, sticky_h, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![id, folder_id, sticky as i64, STICKY_DEFAULT_W, STICKY_DEFAULT_H, now, now],
    )?;
    Ok(id)
}

pub fn update_note(conn: &Connection, id: &str, title: &str, content: &str, plain: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE notes SET title = ?, content = ?, plain = ?, updated_at = ? WHERE id = ?",
        params![title, content, plain, now_ms(), id],
    )?;
    Ok(())
}

pub fn delete_note(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM notes WHERE id = ?", [id])?;
    Ok(())
}

pub fn set_flag(conn: &Connection, id: &str, column: &str, value: bool) -> rusqlite::Result<()> {
    debug_assert!(column == "pinned" || column == "sticky");
    conn.execute(&format!("UPDATE notes SET {column} = ? WHERE id = ?"), params![value as i64, id])?;
    Ok(())
}

pub fn move_note(conn: &Connection, id: &str, folder_id: Option<&str>) -> rusqlite::Result<()> {
    conn.execute("UPDATE notes SET folder_id = ? WHERE id = ?", params![folder_id, id])?;
    Ok(())
}

pub fn set_sticky_color(conn: &Connection, id: &str, color: &str) -> rusqlite::Result<()> {
    conn.execute("UPDATE notes SET sticky_color = ? WHERE id = ?", params![color, id])?;
    Ok(())
}

pub fn sticky_bounds(conn: &Connection, id: &str) -> rusqlite::Result<StickyBounds> {
    conn.query_row(
        "SELECT sticky_x, sticky_y, sticky_w, sticky_h FROM notes WHERE id = ?",
        [id],
        |r| Ok(StickyBounds { x: r.get(0)?, y: r.get(1)?, w: r.get(2)?, h: r.get(3)? }),
    )
}

pub fn save_sticky_position(conn: &Connection, id: &str, x: f64, y: f64) -> rusqlite::Result<()> {
    conn.execute("UPDATE notes SET sticky_x = ?, sticky_y = ? WHERE id = ?", params![x, y, id])?;
    Ok(())
}

pub fn save_sticky_size(conn: &Connection, id: &str, w: f64, h: f64) -> rusqlite::Result<()> {
    conn.execute("UPDATE notes SET sticky_w = ?, sticky_h = ? WHERE id = ?", params![w, h, id])?;
    Ok(())
}

pub fn open_sticky_ids(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT id FROM notes WHERE sticky = 1")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

pub fn list_folders(conn: &Connection) -> rusqlite::Result<Vec<Folder>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.name, (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id)
         FROM folders f ORDER BY f.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| Ok(Folder { id: r.get(0)?, name: r.get(1)?, note_count: r.get(2)? }))?;
    rows.collect()
}

pub fn create_folder(conn: &Connection, name: &str) -> rusqlite::Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO folders (id, name, created_at) VALUES (?, ?, ?)",
        params![id, name, now_ms()],
    )?;
    Ok(id)
}

pub fn rename_folder(conn: &Connection, id: &str, name: &str) -> rusqlite::Result<()> {
    conn.execute("UPDATE folders SET name = ? WHERE id = ?", params![name, id])?;
    Ok(())
}

pub fn delete_folder(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM folders WHERE id = ?", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let dir = std::env::temp_dir().join(format!("catatan-test-{}.db", uuid::Uuid::new_v4()));
        open(&dir).unwrap()
    }

    #[test]
    fn search_folders_pin_and_cascade() {
        let c = mem();
        let f = create_folder(&c, "Kerja").unwrap();
        let a = create_note(&c, Some(&f), false).unwrap();
        let b = create_note(&c, None, false).unwrap();
        update_note(&c, &a, "Rapat klien", "<p>bahas anggaran</p>", "bahas anggaran").unwrap();
        update_note(&c, &b, "Belanja", "<p>kopi</p>", "kopi susu").unwrap();

        let hits = list_notes(&c, &Scope::All, Some("angg")).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, a);

        // Updating text must refresh the index.
        update_note(&c, &a, "Rapat klien", "<p>x</p>", "jadwal baru").unwrap();
        assert!(list_notes(&c, &Scope::All, Some("anggaran")).unwrap().is_empty());
        assert_eq!(list_notes(&c, &Scope::All, Some("jadwal")).unwrap().len(), 1);

        // Quotes in queries must not break FTS syntax.
        assert!(list_notes(&c, &Scope::All, Some("\"kopi")).unwrap().len() == 1);

        assert_eq!(list_notes(&c, &Scope::Folder(f.clone()), None).unwrap().len(), 1);

        set_flag(&c, &b, "pinned", true).unwrap();
        assert_eq!(list_notes(&c, &Scope::All, None).unwrap()[0].id, b);

        // Deleting a folder keeps its notes, unfiled.
        delete_folder(&c, &f).unwrap();
        assert_eq!(get_note(&c, &a).unwrap().unwrap().folder_id, None);

        delete_note(&c, &a).unwrap();
        assert!(list_notes(&c, &Scope::All, Some("jadwal")).unwrap().is_empty());
    }
}
