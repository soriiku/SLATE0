use crate::error::{AppError, AppResult};
use argon2::{
    password_hash::{
        rand_core::{OsRng, RngCore},
        PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
    },
    Algorithm, Argon2, Params, Version,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const NONCE_LEN: usize = 24;
pub const SALT_LEN: usize = 16;

/// Symmetric 256-bit key held strictly in memory and zeroized automatically on drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct VaultKey([u8; 32]);

impl VaultKey {
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VaultStatus {
    pub configured: bool,
    pub unlocked: bool,
    pub failed_attempts: i64,
    pub locked_until: Option<String>,
    pub retry_after_secs: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LockedPayload {
    pub title_hint: String,
    pub content: String,
    pub plain_text: String,
    pub preview_text: String,
}

fn argon2_instance() -> AppResult<Argon2<'static>> {
    // Strong OWASP-recommended Argon2id parameters in production; faster in unit tests.
    #[cfg(test)]
    let params = Params::new(4096, 1, 1, Some(32))
        .map_err(|_| AppError::Internal)?;
    #[cfg(not(test))]
    let params = Params::new(65536, 3, 1, Some(32))
        .map_err(|_| AppError::Internal)?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn random_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

pub fn hash_passphrase(passphrase: &str) -> AppResult<String> {
    if passphrase.chars().count() < 6 {
        return Err(AppError::Validation("Passphrase must be at least 6 characters.".into()));
    }
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = argon2_instance()?;
    let phc = argon2
        .hash_password(passphrase.as_bytes(), &salt)
        .map_err(|_| AppError::Internal)?
        .to_string();
    Ok(phc)
}

pub fn verify_passphrase(passphrase: &str, phc: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc) else {
        return false;
    };
    Argon2::default()
        .verify_password(passphrase.as_bytes(), &parsed)
        .is_ok()
}

pub fn derive_key(passphrase: &str, salt: &[u8]) -> AppResult<VaultKey> {
    let argon2 = argon2_instance()?;
    let mut out = [0u8; 32];
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut out)
        .map_err(|_| AppError::Internal)?;
    Ok(VaultKey(out))
}

pub fn encrypt_bytes(key: &VaultKey, plaintext: &[u8]) -> AppResult<(Vec<u8>, [u8; NONCE_LEN])> {
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), plaintext)
        .map_err(|_| AppError::Internal)?;
    Ok((ciphertext, nonce))
}

pub fn decrypt_bytes(key: &VaultKey, ciphertext: &[u8], nonce: &[u8]) -> AppResult<Vec<u8>> {
    if nonce.len() != NONCE_LEN {
        return Err(AppError::AuthFailed);
    }
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    cipher
        .decrypt(XNonce::from_slice(nonce), ciphertext)
        .map_err(|_| AppError::AuthFailed)
}

fn lockout_duration_secs(attempts: i64) -> Option<i64> {
    if attempts >= 10 {
        Some(900) // 15 min
    } else if attempts >= 8 {
        Some(300) // 5 min
    } else if attempts >= 5 {
        Some(30) // 30 s
    } else {
        None
    }
}

pub fn get_vault_status(conn: &Connection, unlocked: bool) -> AppResult<VaultStatus> {
    let row = conn
        .query_row(
            "SELECT failed_attempts, locked_until FROM vault_config WHERE id = 1",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .optional()?;

    match row {
        None => Ok(VaultStatus {
            configured: false,
            unlocked: false,
            failed_attempts: 0,
            locked_until: None,
            retry_after_secs: 0,
        }),
        Some((failed_attempts, locked_until)) => {
            let mut retry_after_secs = 0i64;
            if let Some(ref ts) = locked_until {
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
                    let rem = (dt.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_seconds();
                    if rem > 0 {
                        retry_after_secs = rem;
                    }
                }
            }
            Ok(VaultStatus {
                configured: true,
                unlocked,
                failed_attempts,
                locked_until: if retry_after_secs > 0 { locked_until } else { None },
                retry_after_secs,
            })
        }
    }
}

pub fn setup_vault(conn: &Connection, passphrase: &str) -> AppResult<VaultKey> {
    let existing: Option<i64> = conn
        .query_row("SELECT id FROM vault_config WHERE id = 1", [], |r| r.get(0))
        .optional()?;
    if existing.is_some() {
        return Err(AppError::Validation("Vault is already configured.".into()));
    }
    let phc = hash_passphrase(passphrase)?;
    let salt = random_salt();
    let salt_b64 = B64.encode(salt);
    let key = derive_key(passphrase, &salt)?;
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO vault_config (id, verifier_phc, kdf_salt_b64, failed_attempts, locked_until, updated_at)
         VALUES (1, ?1, ?2, 0, NULL, ?3)",
        params![phc, salt_b64, now],
    )?;
    Ok(key)
}

pub fn unlock_vault(conn: &Connection, passphrase: &str) -> AppResult<VaultKey> {
    let (phc, salt_b64, attempts, locked_until): (String, String, i64, Option<String>) = conn
        .query_row(
            "SELECT verifier_phc, kdf_salt_b64, failed_attempts, locked_until FROM vault_config WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::Validation("Vault has not been set up yet.".into()))?;

    // Check rate-limit lockout BEFORE running expensive Argon2id verification
    if let Some(ref ts) = locked_until {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
            let rem = (dt.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_seconds();
            if rem > 0 {
                return Err(AppError::RateLimited(rem));
            }
        }
    }

    if !verify_passphrase(passphrase, &phc) {
        let next_attempts = attempts + 1;
        let next_lock = lockout_duration_secs(next_attempts)
            .map(|s| (chrono::Utc::now() + chrono::Duration::seconds(s)).to_rfc3339());
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE vault_config SET failed_attempts = ?1, locked_until = ?2, updated_at = ?3 WHERE id = 1",
            params![next_attempts, next_lock, now],
        )?;
        if let Some(secs) = lockout_duration_secs(next_attempts) {
            return Err(AppError::RateLimited(secs));
        }
        return Err(AppError::AuthFailed);
    }

    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE vault_config SET failed_attempts = 0, locked_until = NULL, updated_at = ?1 WHERE id = 1",
        params![now],
    )?;

    let salt = B64.decode(salt_b64.as_bytes()).map_err(|_| AppError::Internal)?;
    derive_key(passphrase, &salt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::configure_and_migrate;

    #[test]
    fn encrypts_and_decrypts_roundtrip() {
        let salt = random_salt();
        let key = derive_key("strong-passphrase-123", &salt).unwrap();
        let plain = b"Top secret hardware blueprint";
        let (ct, nonce) = encrypt_bytes(&key, plain).unwrap();
        assert_ne!(ct, plain);
        let out = decrypt_bytes(&key, &ct, &nonce).unwrap();
        assert_eq!(out, plain);

        let wrong = derive_key("wrong-passphrase-999", &salt).unwrap();
        assert!(decrypt_bytes(&wrong, &ct, &nonce).is_err());
    }

    #[test]
    fn rate_limits_failed_unlock_attempts() {
        let conn = Connection::open_in_memory().unwrap();
        configure_and_migrate(&conn).unwrap();
        let _k = setup_vault(&conn, "correct-horse-battery").unwrap();

        for _ in 0..4 {
            assert!(matches!(unlock_vault(&conn, "wrong-guess"), Err(AppError::AuthFailed)));
        }
        // 5th failure triggers 30s lockout
        assert!(matches!(unlock_vault(&conn, "wrong-guess"), Err(AppError::RateLimited(_))));
        // Even correct passphrase is blocked during active lockout
        assert!(matches!(
            unlock_vault(&conn, "correct-horse-battery"),
            Err(AppError::RateLimited(_))
        ));
    }
}
