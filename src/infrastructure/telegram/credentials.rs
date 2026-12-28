use zeroize::Zeroizing;

use crate::errors::{AppError, ValidationError};
use crate::infrastructure::secret_store::SecretStore;

const TELEGRAM_BOT_TOKEN_KEY: &str = "telegram_bot_token";

pub fn store_bot_token(store: &dyn SecretStore, token: &str) -> Result<(), AppError> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Required {
            field: "Telegram bot token",
        }
        .into());
    }
    store.store_secret(TELEGRAM_BOT_TOKEN_KEY, trimmed)
}

pub fn load_bot_token(store: &dyn SecretStore) -> Result<Option<Zeroizing<String>>, AppError> {
    store.load_secret(TELEGRAM_BOT_TOKEN_KEY)
}

pub fn delete_bot_token(store: &dyn SecretStore) -> Result<(), AppError> {
    store.delete_secret(TELEGRAM_BOT_TOKEN_KEY)
}
