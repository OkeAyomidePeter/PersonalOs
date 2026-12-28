use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::errors::{AppError, PathError};

/// Resolved per-user locations for the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl AppDirs {
    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("personal_os.sqlite3")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    pub fn files_dir(&self) -> PathBuf {
        self.data_dir.join("files")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }
}

/// Resolve the per-user application directory (`~/.personal_os/` when a home
/// directory is available, keeping the database, backups, logs, and attached
/// files together).
pub fn resolve_app_dirs() -> Result<AppDirs, AppError> {
    if let Some(base_dirs) = directories::BaseDirs::new() {
        let root = base_dirs.home_dir().join(".personal_os");
        return Ok(AppDirs {
            data_dir: root.clone(),
            config_dir: root.clone(),
            cache_dir: root.join("cache"),
        });
    }
    let project_dirs = ProjectDirs::from("com", "PersonalOS", "personal-os")
        .ok_or(PathError::NoAppDataDirectory)?;
    Ok(AppDirs {
        data_dir: project_dirs.data_dir().to_path_buf(),
        config_dir: project_dirs.config_dir().to_path_buf(),
        cache_dir: project_dirs.cache_dir().to_path_buf(),
    })
}

/// Create the application directories, refusing to touch an existing path that
/// is a file. Directories are restricted to the current user where supported.
pub fn ensure_app_dirs(dirs: &AppDirs) -> Result<(), AppError> {
    for path in [
        &dirs.data_dir,
        &dirs.backups_dir(),
        &dirs.files_dir(),
        &dirs.logs_dir(),
        &dirs.config_dir,
        &dirs.cache_dir,
    ] {
        ensure_directory(path)?;
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> Result<(), AppError> {
    if path.exists() {
        let metadata = fs::metadata(path).map_err(|error| PathError::CreateDirectory {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
        if !metadata.is_dir() {
            return Err(PathError::NotADirectory {
                path: path.display().to_string(),
            }
            .into());
        }
        return Ok(());
    }

    fs::create_dir_all(path).map_err(|error| PathError::CreateDirectory {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    restrict_directory_permissions(path)
}

#[cfg(unix)]
fn restrict_directory_permissions(path: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;

    let permissions = fs::Permissions::from_mode(0o700);
    fs::set_permissions(path, permissions).map_err(|error| PathError::CreateDirectory {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_directory_permissions(_path: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dirs(root: &Path) -> AppDirs {
        AppDirs {
            data_dir: root.join("data"),
            config_dir: root.join("config"),
            cache_dir: root.join("cache"),
        }
    }

    #[test]
    fn creates_expected_layout() {
        let temp = tempfile::tempdir().expect("temp dir");
        let dirs = test_dirs(temp.path());

        ensure_app_dirs(&dirs).expect("ensure dirs");

        assert!(dirs.data_dir.is_dir());
        assert!(dirs.backups_dir().is_dir());
        assert!(dirs.logs_dir().is_dir());
        assert!(dirs.config_dir.is_dir());
        assert!(dirs.cache_dir.is_dir());
        assert_eq!(
            dirs.database_path(),
            dirs.data_dir.join("personal_os.sqlite3")
        );
    }

    #[test]
    fn is_idempotent() {
        let temp = tempfile::tempdir().expect("temp dir");
        let dirs = test_dirs(temp.path());
        ensure_app_dirs(&dirs).expect("first call");
        ensure_app_dirs(&dirs).expect("second call");
    }

    #[test]
    fn rejects_existing_file_in_place_of_directory() {
        let temp = tempfile::tempdir().expect("temp dir");
        let dirs = test_dirs(temp.path());
        fs::create_dir_all(&dirs.data_dir).expect("data dir");
        fs::write(dirs.backups_dir(), b"not a directory").expect("blocking file");

        let error = ensure_app_dirs(&dirs).expect_err("must reject file");
        assert!(matches!(
            error,
            AppError::Paths(PathError::NotADirectory { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn restricts_new_directories_to_the_current_user() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().expect("temp dir");
        let dirs = test_dirs(temp.path());
        ensure_app_dirs(&dirs).expect("ensure dirs");

        let mode = fs::metadata(&dirs.data_dir)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
    }
}
