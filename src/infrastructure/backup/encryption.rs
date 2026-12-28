use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::Rng;
use zeroize::Zeroizing;

use crate::errors::{AppError, BackupError};
use crate::infrastructure::backup::format::{
    AEAD_TAG_LEN, BackupHeader, HEADER_LEN, MAX_BACKUP_PLAINTEXT_BYTES, NONCE_LEN, SALT_LEN,
};

pub fn encrypt_backup(plaintext: &[u8], passphrase: &str) -> Result<Vec<u8>, AppError> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    let mut rng = rand::rng();
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce);
    encrypt_backup_with_material(plaintext, passphrase, salt, nonce)
}

pub fn encrypt_backup_with_material(
    plaintext: &[u8],
    passphrase: &str,
    salt: [u8; SALT_LEN],
    nonce: [u8; NONCE_LEN],
) -> Result<Vec<u8>, AppError> {
    if passphrase.trim().is_empty() {
        return Err(
            BackupError::InvalidPassphrase("passphrase must not be blank".to_owned()).into(),
        );
    }
    let plaintext_len = u64::try_from(plaintext.len()).unwrap_or(u64::MAX);
    if plaintext_len > MAX_BACKUP_PLAINTEXT_BYTES {
        return Err(BackupError::SizeLimitExceeded {
            actual_bytes: plaintext_len,
            max_bytes: MAX_BACKUP_PLAINTEXT_BYTES,
        }
        .into());
    }

    let ciphertext_len = plaintext_len
        .checked_add(AEAD_TAG_LEN as u64)
        .ok_or_else(|| BackupError::InvalidFormat("ciphertext length overflow".to_owned()))?;
    let header = BackupHeader::default_with_params(salt, nonce, ciphertext_len);
    let header_bytes = header.encode()?;

    let key = derive_key(passphrase, &header)?;
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    let ciphertext = cipher
        .encrypt(
            &XNonce::from(header.nonce),
            Payload {
                msg: plaintext,
                aad: &header_bytes,
            },
        )
        .map_err(|_| BackupError::Operation("encryption failed".to_owned()))?;

    let mut out = Vec::with_capacity(header_bytes.len() + ciphertext.len());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt_backup(envelope: &[u8], passphrase: &str) -> Result<Zeroizing<Vec<u8>>, AppError> {
    if passphrase.trim().is_empty() {
        return Err(
            BackupError::InvalidPassphrase("passphrase must not be blank".to_owned()).into(),
        );
    }
    let header = BackupHeader::parse(envelope)?;
    let header_bytes = &envelope[..HEADER_LEN];
    let ciphertext = &envelope[HEADER_LEN..];

    let key = derive_key(passphrase, &header)?;
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    let plaintext = cipher
        .decrypt(
            &XNonce::from(header.nonce),
            Payload {
                msg: ciphertext,
                aad: header_bytes,
            },
        )
        .map_err(|_| BackupError::AuthenticationFailed)?;

    Ok(Zeroizing::new(plaintext))
}

fn derive_key(passphrase: &str, header: &BackupHeader) -> Result<Zeroizing<[u8; 32]>, AppError> {
    let params = Params::new(
        header.kdf_memory_kib,
        header.kdf_iterations,
        header.kdf_parallelism,
        Some(32),
    )
    .map_err(|err| BackupError::Operation(format!("invalid Argon2id parameters: {err}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), &header.salt, &mut *key)
        .map_err(|err| BackupError::Operation(format!("key derivation failed: {err}")))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_round_trips_and_rejects_wrong_passphrase_or_tamper() {
        let payload = b"SQLite format 3\0test payload";
        let envelope = encrypt_backup(payload, "correct-horse-battery").expect("encrypt");
        assert!(envelope.starts_with(b"POSBACKUP"));

        let decrypted = decrypt_backup(&envelope, "correct-horse-battery").expect("decrypt");
        assert_eq!(&*decrypted, payload);

        let wrong = decrypt_backup(&envelope, "wrong-passphrase").expect_err("wrong pass");
        assert!(matches!(
            wrong,
            AppError::Backup(BackupError::AuthenticationFailed)
        ));

        let mut tampered = envelope.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        let auth_err = decrypt_backup(&tampered, "correct-horse-battery").expect_err("tamper");
        assert!(matches!(
            auth_err,
            AppError::Backup(BackupError::AuthenticationFailed)
        ));
    }
}
