use std::fs;
use std::path::Path;

use crate::errors::{AppError, BackupError, IntegrationError, ValidationError};
use crate::infrastructure::backup::format::MAGIC;
use crate::infrastructure::telegram::transport::{
    TelegramBotInfo, TelegramTransport, TelegramUploadedFile,
};

pub fn test_connection(
    transport: &dyn TelegramTransport,
    token: &str,
) -> Result<TelegramBotInfo, AppError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(IntegrationError::NotConfigured("bot token is missing".to_owned()).into());
    }
    transport.get_me(token)
}

pub fn upload_encrypted_backup(
    transport: &dyn TelegramTransport,
    token: &str,
    chat_id: &str,
    encrypted_path: &Path,
) -> Result<TelegramUploadedFile, AppError> {
    let token = token.trim();
    let chat_id = chat_id.trim();
    if token.is_empty() {
        return Err(IntegrationError::NotConfigured("bot token is missing".to_owned()).into());
    }
    if chat_id.is_empty() {
        return Err(ValidationError::Required {
            field: "Telegram chat ID",
        }
        .into());
    }

    let bytes = fs::read(encrypted_path)
        .map_err(|err| BackupError::Operation(format!("could not read backup file: {err}")))?;
    if !bytes.starts_with(MAGIC) {
        return Err(BackupError::InvalidFormat(
            "refusing to upload: file is not an encrypted .posbackup archive".to_owned(),
        )
        .into());
    }
    let file_name = encrypted_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("personal-os.posbackup");
    transport.send_document(token, chat_id, file_name, &bytes)
}

pub fn download_encrypted_backup(
    transport: &dyn TelegramTransport,
    token: &str,
    file_id: &str,
    target_path: &Path,
) -> Result<(), AppError> {
    let token = token.trim();
    let file_id = file_id.trim();
    if token.is_empty() {
        return Err(IntegrationError::NotConfigured("bot token is missing".to_owned()).into());
    }
    if file_id.is_empty() {
        return Err(ValidationError::Required {
            field: "Telegram file_id",
        }
        .into());
    }
    let remote_path = transport.get_file_path(token, file_id)?;
    let bytes = transport.download_file(token, &remote_path)?;
    if !bytes.starts_with(MAGIC) {
        return Err(BackupError::InvalidFormat(
            "downloaded file is not a valid .posbackup archive".to_owned(),
        )
        .into());
    }
    fs::write(target_path, &bytes).map_err(|err| {
        BackupError::Operation(format!("could not save downloaded backup: {err}"))
    })?;
    Ok(())
}
