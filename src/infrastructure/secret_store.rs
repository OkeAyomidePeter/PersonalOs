use zeroize::Zeroizing;

use crate::errors::{AppError, IntegrationError};

const SERVICE_NAME: &str = "com.PersonalOS.personal-os";

pub trait SecretStore: Send + Sync {
    fn store_secret(&self, key: &str, secret: &str) -> Result<(), AppError>;
    fn load_secret(&self, key: &str) -> Result<Option<Zeroizing<String>>, AppError>;
    fn delete_secret(&self, key: &str) -> Result<(), AppError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct OsKeyringSecretStore;

impl SecretStore for OsKeyringSecretStore {
    fn store_secret(&self, key: &str, secret: &str) -> Result<(), AppError> {
        let entry = keyring::Entry::new(SERVICE_NAME, key).map_err(|err| {
            IntegrationError::CredentialStore(format!("could not access OS keyring: {err}"))
        })?;
        entry.set_password(secret).map_err(|err| {
            IntegrationError::CredentialStore(format!("could not save secret in OS keyring: {err}"))
        })?;
        Ok(())
    }

    fn load_secret(&self, key: &str) -> Result<Option<Zeroizing<String>>, AppError> {
        let entry = keyring::Entry::new(SERVICE_NAME, key).map_err(|err| {
            IntegrationError::CredentialStore(format!("could not access OS keyring: {err}"))
        })?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(IntegrationError::CredentialStore(format!(
                "could not read secret from OS keyring: {err}"
            ))
            .into()),
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), AppError> {
        let entry = keyring::Entry::new(SERVICE_NAME, key).map_err(|err| {
            IntegrationError::CredentialStore(format!("could not access OS keyring: {err}"))
        })?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(IntegrationError::CredentialStore(format!(
                "could not delete secret from OS keyring: {err}"
            ))
            .into()),
        }
    }
}
