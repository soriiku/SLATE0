use serde::Serialize;
use thiserror::Error;

/// Internal application errors.
/// Never serialize raw SQLite errors, filesystem paths, crypto internals, or stack traces to the frontend.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Validation failed: {0}")]
    Validation(String),

    #[error("Resource not found")]
    NotFound,

    #[error("Vault is locked")]
    VaultLocked,

    #[error("Rate limited: retry in {0}s")]
    RateLimited(i64),

    #[error("Authentication failed")]
    AuthFailed,

    #[error("Sync failed: {0}")]
    Sync(String),

    #[error("Database operation failed")]
    Database(#[from] rusqlite::Error),

    #[error("I/O operation failed")]
    Io(#[from] std::io::Error),

    #[error("State lock poisoned")]
    LockPoisoned,

    #[error("Internal error")]
    Internal,
}

#[derive(Debug, Serialize)]
pub struct PublicError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<i64>,
}

impl AppError {
    pub fn to_public(&self) -> PublicError {
        #[cfg(debug_assertions)]
        eprintln!("[slate0 error] {self:?}");

        match self {
            AppError::Validation(msg) => PublicError {
                code: "VALIDATION_ERROR",
                message: msg.clone(),
                retry_after_secs: None,
            },
            AppError::NotFound => PublicError {
                code: "NOT_FOUND",
                message: "The requested item could not be found.".to_string(),
                retry_after_secs: None,
            },
            AppError::VaultLocked => PublicError {
                code: "VAULT_LOCKED",
                message: "Unlock your Vault to access this note.".to_string(),
                retry_after_secs: None,
            },
            AppError::RateLimited(secs) => PublicError {
                code: "RATE_LIMITED",
                message: format!("Too many failed attempts. Try again in {secs}s."),
                retry_after_secs: Some(*secs),
            },
            AppError::AuthFailed => PublicError {
                code: "AUTH_FAILED",
                message: "Incorrect passphrase.".to_string(),
                retry_after_secs: None,
            },
            AppError::Sync(msg) => PublicError {
                code: "SYNC_ERROR",
                message: msg.clone(),
                retry_after_secs: None,
            },
            AppError::Database(_) => PublicError {
                code: "DATABASE_ERROR",
                message: "Unable to complete storage operation.".to_string(),
                retry_after_secs: None,
            },
            AppError::Io(_) => PublicError {
                code: "IO_ERROR",
                message: "Unable to access local storage.".to_string(),
                retry_after_secs: None,
            },
            AppError::LockPoisoned | AppError::Internal => PublicError {
                code: "INTERNAL_ERROR",
                message: "Something went wrong.".to_string(),
                retry_after_secs: None,
            },
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_public().serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
