//! Commands for private (encrypted) notes and the vault that unlocks them.

use crate::db::{self, Note, NoteSummary, PrivatePayload};
use crate::vault::{self, Key, Session};
use crate::{close_sticky_window, err, notify, AppState, CmdResult};
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, Window};

pub fn seal(key: &Key, payload: &PrivatePayload) -> CmdResult<Vec<u8>> {
    let json = zeroize::Zeroizing::new(serde_json::to_vec(payload).map_err(err)?);
    vault::encrypt(key, &json)
}

fn open_payload(key: &Key, cipher: &[u8]) -> CmdResult<PrivatePayload> {
    let json = vault::decrypt(key, cipher)?;
    serde_json::from_slice(&json).map_err(err)
}

/// Locked notes show no title or preview unless the vault is open.
pub fn reveal_summary(session: &Session, s: &mut NoteSummary) {
    s.title.clear();
    s.snippet.clear();
    if let (Some(key), Some(cipher)) = (session.peek(), s.cipher.as_deref()) {
        if let Ok(p) = open_payload(key, cipher) {
            s.title = p.title;
            s.snippet = db::snippet_of(&p.plain);
        }
    }
}

/// Fill in a private note's content if the vault is open; otherwise leave it empty.
pub fn reveal_note(session: &mut Session, n: &mut Note) -> CmdResult<()> {
    if let (Some(key), Some(cipher)) = (session.key(), n.cipher.as_deref()) {
        let p = open_payload(key, cipher)?;
        n.title = p.title;
        n.content = p.content;
    }
    Ok(())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct VaultChanged {
    unlocked: bool,
}

fn notify_vault(app: &AppHandle, unlocked: bool) {
    let _ = app.emit("vault-changed", VaultChanged { unlocked });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    /// Private notes have been set up on this Mac.
    exists: bool,
    unlocked: bool,
    has_pin: bool,
    /// Touch ID is set up on this Mac (otherwise the system prompt asks for the Mac password).
    biometrics_available: bool,
}

#[tauri::command]
pub fn vault_status(state: State<AppState>) -> CmdResult<VaultStatus> {
    let conn = state.db.lock().map_err(err)?;
    let row = db::get_vault(&conn).map_err(err)?;
    let unlocked = state.vault.lock().map_err(err)?.is_unlocked();
    Ok(VaultStatus {
        exists: row.is_some(),
        unlocked,
        has_pin: row.as_ref().is_some_and(|r| r.pin_hash.is_some()),
        biometrics_available: vault::mac::biometrics_available(),
    })
}

fn validate_pin(pin: &str) -> CmdResult<()> {
    let len = pin.chars().count();
    if !(4..=6).contains(&len) || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err("PIN must be 4–6 digits".into());
    }
    Ok(())
}

async fn hash_pin(pin: zeroize::Zeroizing<String>, salt: Vec<u8>) -> CmdResult<Key> {
    // Argon2 is deliberately slow; keep it off the main thread.
    tauri::async_runtime::spawn_blocking(move || vault::derive_key(&pin, &salt))
        .await
        .map_err(err)?
}

/// Load the vault key from the Keychain and make sure it matches this database.
fn load_checked_key(row: &db::VaultRow) -> CmdResult<Key> {
    let key = vault::mac::load_key()
        .map_err(|_| "The private notes key isn’t in this Mac’s Keychain".to_string())?;
    if !vault::check_verifier(&key, &row.key_check) {
        return Err("The key in the Keychain doesn’t match these private notes".into());
    }
    Ok(key)
}

/// First-time setup: create a random key in the Keychain, optionally with a PIN.
#[tauri::command]
pub async fn setup_vault(app: AppHandle, state: State<'_, AppState>, pin: Option<String>) -> CmdResult<()> {
    let pin = pin.map(zeroize::Zeroizing::new);
    if let Some(p) = pin.as_deref() {
        validate_pin(p)?;
    }
    {
        let conn = state.db.lock().map_err(err)?;
        if db::get_vault(&conn).map_err(err)?.is_some() {
            return Err("Private notes are already turned on".into());
        }
    }
    let key = vault::generate_key();
    vault::mac::store_key(&key).map_err(|e| format!("Couldn’t save the key to the Keychain: {e}"))?;
    let key_check = vault::make_verifier(&key)?;
    let pin_hash = match pin {
        Some(p) => {
            let salt = vault::random_bytes::<16>().to_vec();
            let hash = hash_pin(p, salt.clone()).await?;
            Some((salt, hash))
        }
        None => None,
    };
    {
        let conn = state.db.lock().map_err(err)?;
        db::create_vault(&conn, &key_check).map_err(err)?;
        if let Some((salt, hash)) = &pin_hash {
            db::set_vault_pin(&conn, Some((salt, hash.as_ref()))).map_err(err)?;
        }
        state.vault.lock().map_err(err)?.unlock(key);
    }
    notify_vault(&app, true);
    Ok(())
}

/// Touch ID (or the Mac login password). Returns false if the user cancelled.
#[tauri::command]
pub async fn unlock_vault_system(app: AppHandle, state: State<'_, AppState>) -> CmdResult<bool> {
    let row = {
        let conn = state.db.lock().map_err(err)?;
        db::get_vault(&conn).map_err(err)?.ok_or("Private notes aren’t turned on yet")?
    };
    let ok = tauri::async_runtime::spawn_blocking(|| vault::mac::authenticate("unlock your private notes"))
        .await
        .map_err(err)??;
    if !ok {
        return Ok(false);
    }
    let key = load_checked_key(&row)?;
    state.vault.lock().map_err(err)?.unlock(key);
    notify_vault(&app, true);
    Ok(true)
}

#[tauri::command]
pub async fn unlock_vault_pin(app: AppHandle, state: State<'_, AppState>, pin: String) -> CmdResult<()> {
    let pin = zeroize::Zeroizing::new(pin);
    if let Some(secs) = state.vault.lock().map_err(err)?.pin_wait() {
        return Err(format!("Too many attempts. Try again in {secs} seconds."));
    }
    let row = {
        let conn = state.db.lock().map_err(err)?;
        db::get_vault(&conn).map_err(err)?.ok_or("Private notes aren’t turned on yet")?
    };
    let (Some(salt), Some(expected)) = (row.pin_salt.clone(), row.pin_hash.clone()) else {
        return Err("No PIN is set".into());
    };
    let hash = hash_pin(pin, salt).await?;
    if hash.as_slice() != expected.as_slice() {
        state.vault.lock().map_err(err)?.pin_failed();
        return Err("Wrong PIN".into());
    }
    let key = load_checked_key(&row)?;
    let mut session = state.vault.lock().map_err(err)?;
    session.pin_ok();
    session.unlock(key);
    drop(session);
    notify_vault(&app, true);
    Ok(())
}

#[tauri::command]
pub fn lock_vault(app: AppHandle) -> CmdResult<()> {
    lock(&app);
    Ok(())
}

/// Lock private notes now (also used by the menus).
pub fn lock(app: &AppHandle) {
    if let Ok(mut session) = app.state::<AppState>().vault.lock() {
        session.lock();
    }
    notify_vault(app, false);
}

/// Set, change (Some) or remove (None) the PIN. Needs an open vault.
#[tauri::command]
pub async fn set_vault_pin(state: State<'_, AppState>, pin: Option<String>) -> CmdResult<()> {
    if !state.vault.lock().map_err(err)?.is_unlocked() {
        return Err("Unlock private notes first".into());
    }
    match pin.map(zeroize::Zeroizing::new) {
        Some(p) => {
            validate_pin(&p)?;
            let salt = vault::random_bytes::<16>().to_vec();
            let hash = hash_pin(p, salt.clone()).await?;
            let conn = state.db.lock().map_err(err)?;
            db::set_vault_pin(&conn, Some((&salt, hash.as_ref()))).map_err(err)
        }
        None => {
            let conn = state.db.lock().map_err(err)?;
            db::set_vault_pin(&conn, None).map_err(err)
        }
    }
}

/// Turn a note private (encrypt) or back to normal (decrypt). Needs an open vault.
#[tauri::command]
pub fn set_note_private(app: AppHandle, window: Window, state: State<AppState>, id: String, private: bool) -> CmdResult<()> {
    {
        let conn = state.db.lock().map_err(err)?;
        let mut session = state.vault.lock().map_err(err)?;
        let key = session.key().ok_or("Private notes are locked")?;
        let note = db::get_note(&conn, &id).map_err(err)?.ok_or("Note not found")?;
        match (private, note.locked) {
            (true, false) => {
                let plain: String = conn
                    .query_row("SELECT plain FROM notes WHERE id = ?", [&id], |r| r.get(0))
                    .map_err(err)?;
                let payload = PrivatePayload { title: note.title, content: note.content, plain };
                let cipher = seal(key, &payload)?;
                db::lock_note(&conn, &id, &cipher).map_err(err)?;
                db::scrub(&conn);
            }
            (false, true) => {
                let cipher = note.cipher.as_deref().ok_or("This note’s data is damaged")?;
                let payload = open_payload(key, cipher)?;
                db::unlock_note(&conn, &id, &payload).map_err(err)?;
            }
            _ => {}
        }
    }
    if private {
        close_sticky_window(&app, &id);
    }
    notify(&app, &id, window.label(), false);
    Ok(())
}

/// Locks the vault after a few idle minutes.
pub fn start_auto_lock(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(15));
        let state = app.state::<AppState>();
        let expired = {
            let Ok(mut session) = state.vault.lock() else { continue };
            let expired = session.idle_expired();
            if expired {
                session.lock();
            }
            expired
        };
        if expired {
            notify_vault(&app, false);
        }
    });
}
