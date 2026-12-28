use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

/// Rotate once the active log reaches this size. One rotated file is retained,
/// so diagnostics stay bounded without an external logging dependency.
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

/// Initialise bounded file logging. If the log file cannot be opened, logging
/// falls back to stderr instead of preventing the application from starting.
pub fn init(log_dir: &Path) {
    let log_path = log_dir.join("personal-os.log");
    match open_log_file(&log_path) {
        Ok(writer) => {
            let filter = default_filter();
            let result = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_target(true)
                .with_env_filter(filter)
                .with_writer(writer)
                .try_init();
            if let Err(error) = result {
                eprintln!("Personal OS could not initialise file logging: {error}");
            }
        }
        Err(error) => {
            eprintln!(
                "Personal OS could not open its log file ({error}); logging to standard error instead"
            );
            let _ = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_env_filter(default_filter())
                .with_writer(io::stderr)
                .try_init();
        }
    }
}

fn default_filter() -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("personal_os=info,warn"))
}

fn open_log_file(path: &Path) -> io::Result<SharedLogWriter> {
    if let Ok(metadata) = fs::metadata(path)
        && metadata.len() > MAX_LOG_BYTES
    {
        let rotated = path.with_extension("log.1");
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(path, rotated);
    }

    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Existing logs may predate the private mode; tighten them every start.
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }

    Ok(SharedLogWriter(Arc::new(Mutex::new(file))))
}

#[derive(Clone)]
struct SharedLogWriter(Arc<Mutex<File>>);

impl Write for SharedLogWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let mut file = self
            .0
            .lock()
            .map_err(|_| io::Error::other("log writer lock is poisoned"))?;
        file.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut file = self
            .0
            .lock()
            .map_err(|_| io::Error::other("log writer lock is poisoned"))?;
        file.flush()
    }
}

impl<'a> MakeWriter<'a> for SharedLogWriter {
    type Writer = SharedLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_an_oversized_log_and_creates_a_fresh_file() {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("personal-os.log");
        fs::write(&path, vec![b'x'; (MAX_LOG_BYTES + 1) as usize]).expect("oversized log");

        let mut writer = open_log_file(&path).expect("open log");
        writer.write_all(b"fresh line\n").expect("write");
        writer.flush().expect("flush");

        let rotated = path.with_extension("log.1");
        assert!(rotated.exists(), "previous log retained for diagnostics");
        assert_eq!(
            fs::metadata(&path).expect("active log").len(),
            "fresh line\n".len() as u64
        );
    }

    #[test]
    fn appends_without_rotating_a_small_log() {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("personal-os.log");
        fs::write(&path, b"first\n").expect("existing log");

        let mut writer = open_log_file(&path).expect("open log");
        writer.write_all(b"second\n").expect("write");
        writer.flush().expect("flush");

        assert_eq!(
            fs::read_to_string(&path).expect("read log"),
            "first\nsecond\n"
        );
        assert!(!path.with_extension("log.1").exists());
    }

    #[cfg(unix)]
    #[test]
    fn restricts_log_files_to_the_current_user() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("personal-os.log");
        fs::write(&path, b"old\n").expect("existing log");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o664)).expect("widen mode");

        let mut writer = open_log_file(&path).expect("open log");
        writer.write_all(b"new\n").expect("write");
        writer.flush().expect("flush");

        let mode = fs::metadata(&path).expect("metadata").permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "logs must stay private to the user");
    }
}
