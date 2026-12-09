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
    /// Private note: title/snippet are hidden unless the vault is unlocked.
    pub locked: bool,
    /// Encrypted payload, only used server-side to reveal titles when unlocked.
    #[serde(skip)]
    pub cipher: Option<Vec<u8>>,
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
    pub locked: bool,
    #[serde(skip)]
    pub cipher: Option<Vec<u8>>,
}

/// What gets encrypted for a private note.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PrivatePayload {
    pub title: String,
    pub content: String,
    pub plain: String,
}

pub struct VaultRow {
    /// Known text encrypted with the vault key, to verify the Keychain key.
    pub key_check: Vec<u8>,
    /// Optional PIN, stored as an Argon2id hash.
    pub pin_salt: Option<Vec<u8>>,
    pub pin_hash: Option<Vec<u8>>,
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
        -- Overwrite deleted content so plaintext of locked notes doesn't linger in free pages.
        PRAGMA secure_delete = ON;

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
    migrate(&conn)?;
    Ok(conn)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |r| r.get::<_, String>(1))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(names.iter().any(|n| n == column))
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    if !has_column(conn, "notes", "locked")? {
        conn.execute_batch(
            "ALTER TABLE notes ADD COLUMN locked INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE notes ADD COLUMN cipher BLOB;",
        )?;
    }
    // Early password-based vault: its key was derived from a password, and with
    // Touch ID on it was also stored in the Keychain under the same name the
    // Keychain-key design uses. The old verifier encrypts the same constant with
    // that same key, so it carries over as `key_check` and notes stay readable.
    if has_column(conn, "vault", "salt")? {
        let old: Option<Vec<u8>> = conn
            .query_row("SELECT verifier FROM vault WHERE id = 1", [], |r| r.get(0))
            .optional()?;
        conn.execute_batch("ALTER TABLE vault RENAME TO vault_legacy;")?;
        if let Some(verifier) = old {
            conn.execute_batch(
                "CREATE TABLE vault (
                     id         INTEGER PRIMARY KEY CHECK (id = 1),
                     key_check  BLOB NOT NULL,
                     pin_salt   BLOB,
                     pin_hash   BLOB,
                     created_at INTEGER NOT NULL
                 );",
            )?;
            conn.execute(
                "INSERT INTO vault (id, key_check, created_at) VALUES (1, ?, ?)",
                params![verifier, now_ms()],
            )?;
        }
        conn.execute_batch("DROP TABLE vault_legacy;")?;
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS vault (
             id         INTEGER PRIMARY KEY CHECK (id = 1),
             key_check  BLOB NOT NULL,
             pin_salt   BLOB,
             pin_hash   BLOB,
             created_at INTEGER NOT NULL
         );
         -- Make FTS5 physically remove deleted tokens from its index.
         INSERT INTO notes_fts(notes_fts, rank) VALUES ('secure-delete', 1);",
    )?;
    Ok(())
}

/// Flush the WAL into the main file and truncate it, so old plaintext pages are gone.
pub fn scrub(conn: &Connection) {
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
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
pub fn snippet_of(plain: &str) -> String {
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
        locked: row.get::<_, i64>(8)? != 0,
        cipher: row.get(9)?,
    })
}

const SUMMARY_COLS: &str =
    "n.id, n.folder_id, n.title, n.plain, n.pinned, n.sticky, n.sticky_color, n.updated_at, n.locked, n.cipher";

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
        "SELECT id, folder_id, title, content, pinned, sticky, sticky_color, created_at, updated_at, locked, cipher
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
                locked: r.get::<_, i64>(9)? != 0,
                cipher: r.get(10)?,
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
        "UPDATE notes SET title = ?, content = ?, plain = ?, updated_at = ? WHERE id = ? AND locked = 0",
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
    let mut stmt = conn.prepare("SELECT id FROM notes WHERE sticky = 1 AND locked = 0")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

// ---------- private notes ----------

/// Store a note as private: plaintext columns are wiped (and leave the search index).
pub fn lock_note(conn: &Connection, id: &str, cipher: &[u8]) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE notes SET locked = 1, cipher = ?, title = '', content = '', plain = '', sticky = 0 WHERE id = ?",
        params![cipher, id],
    )?;
    Ok(())
}

pub fn update_locked_note(conn: &Connection, id: &str, cipher: &[u8]) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE notes SET cipher = ?, updated_at = ? WHERE id = ? AND locked = 1",
        params![cipher, now_ms(), id],
    )?;
    Ok(())
}

/// Make a private note normal again.
pub fn unlock_note(conn: &Connection, id: &str, p: &PrivatePayload) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE notes SET locked = 0, cipher = NULL, title = ?, content = ?, plain = ? WHERE id = ?",
        params![p.title, p.content, p.plain, id],
    )?;
    Ok(())
}

pub fn is_locked(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.query_row("SELECT locked FROM notes WHERE id = ?", [id], |r| r.get::<_, i64>(0))
        .optional()
        .map(|v| v.unwrap_or(0) != 0)
}

pub fn get_vault(conn: &Connection) -> rusqlite::Result<Option<VaultRow>> {
    conn.query_row("SELECT key_check, pin_salt, pin_hash FROM vault WHERE id = 1", [], |r| {
        Ok(VaultRow { key_check: r.get(0)?, pin_salt: r.get(1)?, pin_hash: r.get(2)? })
    })
    .optional()
}

pub fn create_vault(conn: &Connection, key_check: &[u8]) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO vault (id, key_check, created_at) VALUES (1, ?, ?)",
        params![key_check, now_ms()],
    )?;
    Ok(())
}

pub fn set_vault_pin(conn: &Connection, pin: Option<(&[u8], &[u8])>) -> rusqlite::Result<()> {
    let (salt, hash) = match pin {
        Some((s, h)) => (Some(s), Some(h)),
        None => (None, None),
    };
    conn.execute("UPDATE vault SET pin_salt = ?, pin_hash = ? WHERE id = 1", params![salt, hash])?;
    Ok(())
}

/// Most recently edited regular notes, for the menu bar icon.
pub fn recent_notes(conn: &Connection, limit: usize) -> rusqlite::Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, title FROM notes WHERE locked = 0 AND title != '' ORDER BY updated_at DESC LIMIT ?",
    )?;
    let rows = stmt.query_map([limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// Notes with no text at all (regular, not open as a sticky).
const EMPTY_NOTE: &str = "locked = 0 AND sticky = 0 AND trim(plain, ' ' || char(9, 10, 13)) = ''";

/// Delete the note if it has no text. Returns true if it was deleted.
pub fn discard_if_empty(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    let n = conn.execute(&format!("DELETE FROM notes WHERE id = ? AND {EMPTY_NOTE}"), [id])?;
    Ok(n > 0)
}

/// Delete every empty note; returns their ids.
pub fn purge_empty(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(&format!("DELETE FROM notes WHERE {EMPTY_NOTE} RETURNING id"))?;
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
        let dir = std::env::temp_dir().join(format!("manotes-test-{}.db", uuid::Uuid::new_v4()));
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

        // Locking a note removes its text from the plaintext columns and the search index.
        update_note(&c, &b, "Rahasia", "<p>pin bank</p>", "Rahasia\npin bank 1234").unwrap();
        assert_eq!(list_notes(&c, &Scope::All, Some("1234")).unwrap().len(), 1);
        lock_note(&c, &b, b"ciphertext").unwrap();
        assert!(list_notes(&c, &Scope::All, Some("1234")).unwrap().is_empty());
        assert!(list_notes(&c, &Scope::All, Some("Rahasia")).unwrap().is_empty());
        let n = get_note(&c, &b).unwrap().unwrap();
        assert!(n.locked && n.content.is_empty() && n.title.is_empty());
        // Plain edits can't overwrite a locked note.
        update_note(&c, &b, "x", "x", "x").unwrap();
        assert!(get_note(&c, &b).unwrap().unwrap().title.is_empty());
        unlock_note(&c, &b, &PrivatePayload { title: "Rahasia".into(), content: "<p>pin</p>".into(), plain: "Rahasia\npin".into() }).unwrap();
        assert_eq!(list_notes(&c, &Scope::All, Some("Rahasia")).unwrap().len(), 1);

        // Empty notes are discarded; notes with text, private notes and stickies are kept.
        let empty = create_note(&c, None, false).unwrap();
        let blank = create_note(&c, None, false).unwrap();
        update_note(&c, &blank, "", "<p></p>", " \n ").unwrap();
        let sticky = create_note(&c, None, true).unwrap();
        assert!(!discard_if_empty(&c, &a).unwrap());
        assert!(discard_if_empty(&c, &empty).unwrap());
        let mut purged = purge_empty(&c).unwrap();
        purged.sort();
        assert_eq!(purged, vec![blank.clone()]);
        assert!(get_note(&c, &sticky).unwrap().is_some());

        delete_note(&c, &a).unwrap();
        assert!(list_notes(&c, &Scope::All, Some("jadwal")).unwrap().is_empty());
    }
}
