use crate::errors::{AppError, BackupError};

pub const MAGIC: &[u8; 9] = b"POSBACKUP";
pub const FORMAT_VERSION_1: u16 = 1;
pub const KDF_ID_ARGON2ID: u8 = 1;

pub const DEFAULT_KDF_MEMORY_KIB: u32 = 64 * 1024; // 64 MiB
pub const DEFAULT_KDF_ITERATIONS: u32 = 3;
pub const DEFAULT_KDF_PARALLELISM: u32 = 1;

pub const MIN_KDF_MEMORY_KIB: u32 = 8 * 1024;
pub const MAX_KDF_MEMORY_KIB: u32 = 512 * 1024;
pub const MIN_KDF_ITERATIONS: u32 = 1;
pub const MAX_KDF_ITERATIONS: u32 = 20;
pub const MIN_KDF_PARALLELISM: u32 = 1;
pub const MAX_KDF_PARALLELISM: u32 = 16;

pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;
pub const AEAD_TAG_LEN: usize = 16;
pub const MAX_BACKUP_PLAINTEXT_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB
pub const HEADER_LEN: usize = 9 + 2 + 1 + 4 + 4 + 4 + SALT_LEN + NONCE_LEN + 8; // 72 bytes

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupHeader {
    pub format_version: u16,
    pub kdf_id: u8,
    pub kdf_memory_kib: u32,
    pub kdf_iterations: u32,
    pub kdf_parallelism: u32,
    pub salt: [u8; SALT_LEN],
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext_length: u64,
}

impl BackupHeader {
    pub fn default_with_params(
        salt: [u8; SALT_LEN],
        nonce: [u8; NONCE_LEN],
        ciphertext_length: u64,
    ) -> Self {
        Self {
            format_version: FORMAT_VERSION_1,
            kdf_id: KDF_ID_ARGON2ID,
            kdf_memory_kib: DEFAULT_KDF_MEMORY_KIB,
            kdf_iterations: DEFAULT_KDF_ITERATIONS,
            kdf_parallelism: DEFAULT_KDF_PARALLELISM,
            salt,
            nonce,
            ciphertext_length,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, AppError> {
        self.validate()?;
        let mut out = Vec::with_capacity(HEADER_LEN);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.format_version.to_le_bytes());
        out.push(self.kdf_id);
        out.extend_from_slice(&self.kdf_memory_kib.to_le_bytes());
        out.extend_from_slice(&self.kdf_iterations.to_le_bytes());
        out.extend_from_slice(&self.kdf_parallelism.to_le_bytes());
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&self.nonce);
        out.extend_from_slice(&self.ciphertext_length.to_le_bytes());
        Ok(out)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, AppError> {
        if bytes.len() < HEADER_LEN {
            return Err(BackupError::InvalidFormat(
                "file is shorter than the backup header".to_owned(),
            )
            .into());
        }
        if &bytes[0..9] != MAGIC {
            return Err(
                BackupError::InvalidFormat("missing POSBACKUP file magic".to_owned()).into(),
            );
        }
        let format_version = u16::from_le_bytes([bytes[9], bytes[10]]);
        let kdf_id = bytes[11];
        let kdf_memory_kib = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let kdf_iterations = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let kdf_parallelism = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);

        let mut salt = [0u8; SALT_LEN];
        salt.copy_from_slice(&bytes[24..40]);
        let mut nonce = [0u8; NONCE_LEN];
        nonce.copy_from_slice(&bytes[40..64]);
        let ciphertext_length = u64::from_le_bytes([
            bytes[64], bytes[65], bytes[66], bytes[67], bytes[68], bytes[69], bytes[70], bytes[71],
        ]);

        let header = Self {
            format_version,
            kdf_id,
            kdf_memory_kib,
            kdf_iterations,
            kdf_parallelism,
            salt,
            nonce,
            ciphertext_length,
        };
        header.validate()?;

        let expected_total = u64::try_from(HEADER_LEN)
            .ok()
            .and_then(|h| h.checked_add(header.ciphertext_length))
            .ok_or_else(|| BackupError::InvalidFormat("ciphertext length overflow".to_owned()))?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) != expected_total {
            return Err(BackupError::InvalidFormat(
                "backup file size does not match header ciphertext length".to_owned(),
            )
            .into());
        }
        Ok(header)
    }

    pub fn validate(&self) -> Result<(), AppError> {
        if self.format_version != FORMAT_VERSION_1 {
            return Err(BackupError::InvalidFormat(format!(
                "unsupported backup format version {}",
                self.format_version
            ))
            .into());
        }
        if self.kdf_id != KDF_ID_ARGON2ID {
            return Err(BackupError::InvalidFormat(format!(
                "unsupported KDF identifier {}",
                self.kdf_id
            ))
            .into());
        }
        if !(MIN_KDF_MEMORY_KIB..=MAX_KDF_MEMORY_KIB).contains(&self.kdf_memory_kib) {
            return Err(BackupError::InvalidFormat(
                "KDF memory parameter out of safe bounds".to_owned(),
            )
            .into());
        }
        if !(MIN_KDF_ITERATIONS..=MAX_KDF_ITERATIONS).contains(&self.kdf_iterations) {
            return Err(BackupError::InvalidFormat(
                "KDF iterations parameter out of safe bounds".to_owned(),
            )
            .into());
        }
        if !(MIN_KDF_PARALLELISM..=MAX_KDF_PARALLELISM).contains(&self.kdf_parallelism) {
            return Err(BackupError::InvalidFormat(
                "KDF parallelism parameter out of safe bounds".to_owned(),
            )
            .into());
        }
        let max_ciphertext = MAX_BACKUP_PLAINTEXT_BYTES + AEAD_TAG_LEN as u64;
        if self.ciphertext_length < AEAD_TAG_LEN as u64 || self.ciphertext_length > max_ciphertext {
            return Err(BackupError::InvalidFormat(
                "ciphertext length is out of bounds".to_owned(),
            )
            .into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_round_trips_and_rejects_bad_magic_or_kdf_bounds() {
        let header = BackupHeader::default_with_params([1u8; SALT_LEN], [2u8; NONCE_LEN], 32);
        let mut encoded = header.encode().expect("encode");
        assert_eq!(encoded.len(), HEADER_LEN);
        encoded.extend_from_slice(&[0u8; 32]);

        let parsed = BackupHeader::parse(&encoded).expect("parse");
        assert_eq!(parsed, header);

        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        assert!(BackupHeader::parse(&bad_magic).is_err());

        let mut bad_kdf = header;
        bad_kdf.kdf_memory_kib = MAX_KDF_MEMORY_KIB + 1;
        assert!(bad_kdf.validate().is_err());
    }
}
