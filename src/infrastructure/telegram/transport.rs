use std::time::Duration;

use serde::Deserialize;

use crate::errors::{AppError, IntegrationError};

const TELEGRAM_API_BASE: &str = "https://api.telegram.org";
const MAX_JSON_RESPONSE_BYTES: u64 = 1024 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 260 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramBotInfo {
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramUploadedFile {
    pub file_id: String,
    pub message_id: i64,
}

pub trait TelegramTransport: Send + Sync {
    fn get_me(&self, token: &str) -> Result<TelegramBotInfo, AppError>;
    fn send_document(
        &self,
        token: &str,
        chat_id: &str,
        file_name: &str,
        encrypted_bytes: &[u8],
    ) -> Result<TelegramUploadedFile, AppError>;
    fn get_file_path(&self, token: &str, file_id: &str) -> Result<String, AppError>;
    fn download_file(&self, token: &str, file_path: &str) -> Result<Vec<u8>, AppError>;
}

#[derive(Debug, Deserialize)]
struct ApiEnvelope<T> {
    ok: bool,
    result: Option<T>,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GetMeResult {
    username: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SendDocumentResult {
    message_id: i64,
    document: Option<DocumentObj>,
}

#[derive(Debug, Deserialize)]
struct DocumentObj {
    file_id: String,
}

#[derive(Debug, Deserialize)]
struct GetFileResult {
    file_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UreqTelegramTransport {
    agent: ureq::Agent,
}

impl Default for UreqTelegramTransport {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build();
        Self {
            agent: config.into(),
        }
    }
}

impl TelegramTransport for UreqTelegramTransport {
    fn get_me(&self, token: &str) -> Result<TelegramBotInfo, AppError> {
        let url = format!("{TELEGRAM_API_BASE}/bot{token}/getMe");
        let mut resp =
            self.agent.get(&url).call().map_err(|_| {
                IntegrationError::Transport("could not reach Telegram API".to_owned())
            })?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .with_config()
            .limit(MAX_JSON_RESPONSE_BYTES)
            .read_to_string()
            .map_err(|_| {
                IntegrationError::Transport("invalid response from Telegram".to_owned())
            })?;
        if status == 429 {
            return Err(
                IntegrationError::Transport("Telegram rate limit exceeded".to_owned()).into(),
            );
        }
        let parsed: ApiEnvelope<GetMeResult> = serde_json::from_str(&body)
            .map_err(|_| IntegrationError::Transport("malformed JSON from Telegram".to_owned()))?;
        if !parsed.ok {
            return Err(IntegrationError::Transport(
                parsed
                    .description
                    .unwrap_or_else(|| format!("Telegram returned HTTP {status}")),
            )
            .into());
        }
        let username = parsed
            .result
            .and_then(|r| r.username)
            .unwrap_or_else(|| "bot".to_owned());
        Ok(TelegramBotInfo { username })
    }

    fn send_document(
        &self,
        token: &str,
        chat_id: &str,
        file_name: &str,
        encrypted_bytes: &[u8],
    ) -> Result<TelegramUploadedFile, AppError> {
        let boundary = format!("----posbackup{}", uuid::Uuid::new_v4().simple());
        let mut body = Vec::with_capacity(encrypted_bytes.len() + 512);
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"chat_id\"\r\n\r\n{chat_id}\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"document\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(encrypted_bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let url = format!("{TELEGRAM_API_BASE}/bot{token}/sendDocument");
        let content_type = format!("multipart/form-data; boundary={boundary}");
        let mut resp = self
            .agent
            .post(&url)
            .header("Content-Type", &content_type)
            .send(&body[..])
            .map_err(|_| IntegrationError::Transport("upload to Telegram failed".to_owned()))?;
        let status = resp.status().as_u16();
        let text = resp
            .body_mut()
            .with_config()
            .limit(MAX_JSON_RESPONSE_BYTES)
            .read_to_string()
            .map_err(|_| {
                IntegrationError::Transport("invalid upload response from Telegram".to_owned())
            })?;
        if status == 429 {
            return Err(
                IntegrationError::Transport("Telegram rate limit exceeded".to_owned()).into(),
            );
        }
        let parsed: ApiEnvelope<SendDocumentResult> =
            serde_json::from_str(&text).map_err(|_| {
                IntegrationError::Transport("malformed upload JSON from Telegram".to_owned())
            })?;
        if !parsed.ok {
            return Err(IntegrationError::Transport(
                parsed
                    .description
                    .unwrap_or_else(|| "Telegram rejected upload".to_owned()),
            )
            .into());
        }
        let res = parsed
            .result
            .ok_or_else(|| IntegrationError::Transport("missing upload result".to_owned()))?;
        let file_id = res.document.map(|d| d.file_id).ok_or_else(|| {
            IntegrationError::Transport("missing file_id in Telegram response".to_owned())
        })?;
        Ok(TelegramUploadedFile {
            file_id,
            message_id: res.message_id,
        })
    }

    fn get_file_path(&self, token: &str, file_id: &str) -> Result<String, AppError> {
        let url = format!("{TELEGRAM_API_BASE}/bot{token}/getFile?file_id={file_id}");
        let mut resp =
            self.agent.get(&url).call().map_err(|_| {
                IntegrationError::Transport("could not query Telegram file".to_owned())
            })?;
        let text = resp
            .body_mut()
            .with_config()
            .limit(MAX_JSON_RESPONSE_BYTES)
            .read_to_string()
            .map_err(|_| IntegrationError::Transport("invalid getFile response".to_owned()))?;
        let parsed: ApiEnvelope<GetFileResult> = serde_json::from_str(&text)
            .map_err(|_| IntegrationError::Transport("malformed getFile JSON".to_owned()))?;
        if !parsed.ok {
            return Err(IntegrationError::Transport(
                parsed
                    .description
                    .unwrap_or_else(|| "Telegram getFile failed".to_owned()),
            )
            .into());
        }
        parsed.result.and_then(|r| r.file_path).ok_or_else(|| {
            IntegrationError::Transport("Telegram did not return a file_path".to_owned()).into()
        })
    }

    fn download_file(&self, token: &str, file_path: &str) -> Result<Vec<u8>, AppError> {
        let url = format!("{TELEGRAM_API_BASE}/file/bot{token}/{file_path}");
        let mut resp = self.agent.get(&url).call().map_err(|_| {
            IntegrationError::Transport("could not download file from Telegram".to_owned())
        })?;
        if !resp.status().is_success() {
            return Err(IntegrationError::Transport(format!(
                "Telegram file download returned HTTP {}",
                resp.status().as_u16()
            ))
            .into());
        }
        resp.body_mut()
            .with_config()
            .limit(MAX_DOWNLOAD_BYTES)
            .read_to_vec()
            .map_err(|_| {
                IntegrationError::Transport("failed reading downloaded backup".to_owned()).into()
            })
    }
}
