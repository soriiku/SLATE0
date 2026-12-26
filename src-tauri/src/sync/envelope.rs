use crate::crypto::{decrypt_bytes, derive_key, encrypt_bytes, random_salt};
use crate::error::{AppError, AppResult};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};

pub const ENVELOPE_FORMAT: &str = "SLATE0_SYNC_V1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncEnvelope {
    pub format: String,
    pub device_id: String,
    pub note_id: String,
    pub encrypted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salt_b64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce_b64: Option<String>,
    pub payload_b64: String,
    pub created_at: String,
}

pub fn pack_envelope(
    device_id: &str,
    note_id: &str,
    raw_delta: &[u8],
    sync_passphrase: Option<&str>,
) -> AppResult<Vec<u8>> {
    let (encrypted, salt_b64, nonce_b64, payload_b64) = match sync_passphrase {
        Some(pass) if !pass.is_empty() => {
            let salt = random_salt();
            let key = derive_key(pass, &salt)?;
            let (ct, nonce) = encrypt_bytes(&key, raw_delta)?;
            (
                true,
                Some(B64.encode(salt)),
                Some(B64.encode(nonce)),
                B64.encode(ct),
            )
        }
        _ => (false, None, None, B64.encode(raw_delta)),
    };

    let env = SyncEnvelope {
        format: ENVELOPE_FORMAT.to_string(),
        device_id: device_id.to_string(),
        note_id: note_id.to_string(),
        encrypted,
        salt_b64,
        nonce_b64,
        payload_b64,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    serde_json::to_vec(&env).map_err(|_| AppError::Internal)
}

pub fn unpack_envelope(bytes: &[u8], sync_passphrase: Option<&str>) -> AppResult<(SyncEnvelope, Vec<u8>)> {
    let env: SyncEnvelope = serde_json::from_slice(bytes)
        .map_err(|_| AppError::Sync("Invalid sync envelope format.".into()))?;
    if env.format != ENVELOPE_FORMAT {
        return Err(AppError::Sync("Unsupported sync envelope version.".into()));
    }
    let raw_payload = B64
        .decode(env.payload_b64.as_bytes())
        .map_err(|_| AppError::Sync("Corrupted sync payload encoding.".into()))?;

    let delta = if env.encrypted {
        let pass = sync_passphrase
            .filter(|p| !p.is_empty())
            .ok_or_else(|| AppError::Sync("Sync passphrase required to decrypt remote deltas.".into()))?;
        let salt = B64
            .decode(env.salt_b64.as_deref().unwrap_or("").as_bytes())
            .map_err(|_| AppError::Sync("Missing encryption salt.".into()))?;
        let nonce = B64
            .decode(env.nonce_b64.as_deref().unwrap_or("").as_bytes())
            .map_err(|_| AppError::Sync("Missing encryption nonce.".into()))?;
        let key = derive_key(pass, &salt)?;
        decrypt_bytes(&key, &raw_payload, &nonce)?
    } else {
        raw_payload
    };

    Ok((env, delta))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2ee_envelope_roundtrip() {
        let delta = b"binary-yrs-delta-payload";
        let packed = pack_envelope("dev1", "note1", delta, Some("sync-secret-pass")).unwrap();
        let (env, unpacked) = unpack_envelope(&packed, Some("sync-secret-pass")).unwrap();
        assert!(env.encrypted);
        assert_eq!(unpacked, delta);
        assert!(unpack_envelope(&packed, Some("wrong-pass")).is_err());
        assert!(unpack_envelope(&packed, None).is_err());
    }
}
