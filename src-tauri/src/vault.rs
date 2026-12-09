//! Private notes: a random 256-bit key + AES-256-GCM.
//!
//! The key is generated once and kept in the macOS Keychain, never in the
//! database. The app only loads it after Touch ID / the Mac login password,
//! or the optional PIN, and keeps it in memory only while unlocked.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

pub type Key = Zeroizing<[u8; 32]>;

const NONCE_LEN: usize = 12;
/// Fixed forever: existing vaults store this text encrypted to verify their key.
const VERIFIER_PLAINTEXT: &[u8] = b"catatan-vault-v1";
/// Lock automatically after this long without touching a private note.
pub const AUTO_LOCK_AFTER: Duration = Duration::from_secs(5 * 60);

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).expect("OS random number generator unavailable");
    buf
}

pub fn generate_key() -> Key {
    Zeroizing::new(random_bytes::<32>())
}

/// Argon2id, 64 MiB, 3 passes: roughly a third of a second per guess.
/// Used to store the PIN as a slow hash.
pub fn derive_key(password: &str, salt: &[u8]) -> Result<Key, String> {
    let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| e.to_string())?;
    Ok(key)
}

/// Output layout: 12-byte random nonce followed by ciphertext + tag.
pub fn encrypt(key: &Key, plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|e| e.to_string())?;
    let nonce_bytes = random_bytes::<NONCE_LEN>();
    let nonce = Nonce::try_from(&nonce_bytes[..]).map_err(|_| "bad nonce length".to_string())?;
    let ct = cipher.encrypt(&nonce, plaintext).map_err(|_| "encryption failed".to_string())?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn decrypt(key: &Key, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    if blob.len() < NONCE_LEN {
        return Err("corrupt data".into());
    }
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|e| e.to_string())?;
    let nonce = Nonce::try_from(&blob[..NONCE_LEN]).map_err(|_| "bad nonce length".to_string())?;
    cipher
        .decrypt(&nonce, &blob[NONCE_LEN..])
        .map(Zeroizing::new)
        .map_err(|_| "wrong key or corrupt data".into())
}

pub fn make_verifier(key: &Key) -> Result<Vec<u8>, String> {
    encrypt(key, VERIFIER_PLAINTEXT)
}

pub fn check_verifier(key: &Key, verifier: &[u8]) -> bool {
    decrypt(key, verifier).map(|p| p.as_slice() == VERIFIER_PLAINTEXT).unwrap_or(false)
}

/// In-memory unlock state.
#[derive(Default)]
pub struct Session {
    key: Option<Key>,
    last_used: Option<Instant>,
    /// Wrong PIN attempts in a row, and when the next attempt is allowed.
    failed_pins: u32,
    pin_blocked_until: Option<Instant>,
}

impl Session {
    pub fn unlock(&mut self, key: Key) {
        self.key = Some(key);
        self.last_used = Some(Instant::now());
    }
    pub fn lock(&mut self) {
        self.key = None; // Zeroizing wipes it
        self.last_used = None;
    }
    pub fn is_unlocked(&self) -> bool {
        self.key.is_some()
    }
    /// Returns the key and counts as activity for auto-lock.
    pub fn key(&mut self) -> Option<&Key> {
        if self.key.is_some() {
            self.last_used = Some(Instant::now());
        }
        self.key.as_ref()
    }
    /// Read the key without counting as activity (e.g. list refreshes).
    pub fn peek(&self) -> Option<&Key> {
        self.key.as_ref()
    }
    /// Seconds to wait before another PIN attempt, if any.
    pub fn pin_wait(&self) -> Option<u64> {
        self.pin_blocked_until
            .and_then(|t| t.checked_duration_since(Instant::now()))
            .map(|d| d.as_secs() + 1)
    }
    pub fn pin_failed(&mut self) {
        self.failed_pins += 1;
        // After 5 misses: 30 s, then 60 s, 120 s, ... capped at 1 hour.
        if self.failed_pins >= 5 {
            let secs = (30u64 << (self.failed_pins - 5).min(7)).min(3600);
            self.pin_blocked_until = Some(Instant::now() + Duration::from_secs(secs));
        }
    }
    pub fn pin_ok(&mut self) {
        self.failed_pins = 0;
        self.pin_blocked_until = None;
    }
    pub fn idle_expired(&self) -> bool {
        matches!((self.key.as_ref(), self.last_used), (Some(_), Some(t)) if t.elapsed() >= AUTO_LOCK_AFTER)
    }
}

// ---------- macOS Keychain + Touch ID ----------

#[cfg(target_os = "macos")]
pub mod mac {
    use super::Key;
    use security_framework::passwords::{get_generic_password, set_generic_password};
    use zeroize::Zeroizing;

    const SERVICE: &str = "app.manotes.desktop.vault";
    /// Name used before the app was renamed to MaNotes.
    const LEGACY_SERVICE: &str = "app.catatan.desktop.vault";
    const ACCOUNT: &str = "vault-key";

    pub fn store_key(key: &Key) -> Result<(), String> {
        set_generic_password(SERVICE, ACCOUNT, key.as_ref()).map_err(|e| e.to_string())
    }

    pub fn load_key() -> Result<Key, String> {
        let bytes = match get_generic_password(SERVICE, ACCOUNT) {
            Ok(b) => Zeroizing::new(b),
            Err(_) => {
                // Copy the key over from the old name (the old item is left as a backup).
                let b = Zeroizing::new(get_generic_password(LEGACY_SERVICE, ACCOUNT).map_err(|e| e.to_string())?);
                let _ = set_generic_password(SERVICE, ACCOUNT, &b);
                b
            }
        };
        let arr: [u8; 32] = bytes.as_slice().try_into().map_err(|_| "bad key in Keychain".to_string())?;
        Ok(Zeroizing::new(arr))
    }

    pub fn biometrics_available() -> bool {
        use objc2_local_authentication::{LAContext, LAPolicy};
        unsafe {
            let ctx = LAContext::new();
            ctx.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthenticationWithBiometrics).is_ok()
        }
    }

    /// Shows the system prompt (Touch ID, with "Use Password" for the Mac
    /// login password) and blocks until the user answers.
    pub fn authenticate(reason: &str) -> Result<bool, String> {
        use block2::RcBlock;
        use objc2::runtime::Bool;
        use objc2_foundation::{NSError, NSString};
        use objc2_local_authentication::{LAContext, LAPolicy};
        use std::sync::mpsc;

        let (tx, rx) = mpsc::channel::<bool>();
        unsafe {
            let ctx = LAContext::new();
            let reply = RcBlock::new(move |ok: Bool, _err: *mut NSError| {
                let _ = tx.send(ok.as_bool());
            });
            ctx.evaluatePolicy_localizedReason_reply(
                LAPolicy::DeviceOwnerAuthentication,
                &NSString::from_str(reason),
                &reply,
            );
            let ok = rx.recv().map_err(|e| e.to_string())?;
            Ok(ok)
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub mod mac {
    use super::Key;
    pub fn store_key(_: &Key) -> Result<(), String> {
        Err("Touch ID is only available on macOS".into())
    }
    pub fn load_key() -> Result<Key, String> {
        Err("Touch ID is only available on macOS".into())
    }
    pub fn biometrics_available() -> bool {
        false
    }
    pub fn authenticate(_: &str) -> Result<bool, String> {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_backoff() {
        let mut s = Session::default();
        for _ in 0..4 {
            s.pin_failed();
        }
        assert!(s.pin_wait().is_none());
        s.pin_failed();
        assert!(s.pin_wait().unwrap() >= 29);
        s.pin_ok();
        assert!(s.pin_wait().is_none());
    }

    #[test]
    fn roundtrip_and_wrong_key() {
        let salt = random_bytes::<16>();
        let key = derive_key("rahasia123", &salt).unwrap();
        assert_eq!(*derive_key("rahasia123", &salt).unwrap(), *key);
        assert_ne!(*generate_key(), *generate_key());
        let blob = encrypt(&key, b"note content").unwrap();
        assert_ne!(&blob[NONCE_LEN..], b"note content");
        assert_eq!(decrypt(&key, &blob).unwrap().as_slice(), b"note content");

        let wrong = derive_key("wrong", &salt).unwrap();
        assert!(decrypt(&wrong, &blob).is_err());

        let v = make_verifier(&key).unwrap();
        assert!(check_verifier(&key, &v));
        assert!(!check_verifier(&wrong, &v));

        // Same plaintext encrypts differently each time (fresh nonce).
        assert_ne!(encrypt(&key, b"x").unwrap(), encrypt(&key, b"x").unwrap());
    }
}
