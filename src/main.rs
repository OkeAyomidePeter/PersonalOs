#![forbid(unsafe_code)]

use std::process::ExitCode;

use personal_os::app::{AppServices, PersonalOsApp};
use personal_os::domain::settings::AppSettings;
use personal_os::errors::{AppError, to_user_message};
use personal_os::infrastructure::clock::{Clock, SystemClock};
use personal_os::infrastructure::logging;
use personal_os::storage::connection::{open_database, run_integrity_check};
use personal_os::storage::migrations::{
    apply_pending_migrations, verify_expected_tables, verify_supported_schema,
};
use personal_os::storage::paths::{ensure_app_dirs, resolve_app_dirs};
use personal_os::storage::repositories::settings_repo;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let message = to_user_message(&error);
            eprintln!("{}: {}", message.title, message.detail);
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(&message.title)
                .set_description(&message.detail)
                .show();
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), AppError> {
    let dirs = resolve_app_dirs()?;
    ensure_app_dirs(&dirs)?;
    logging::init(&dirs.logs_dir());
    tracing::info!("Personal OS is starting");

    let clock = SystemClock;
    let database_path = dirs.database_path();
    let mut database = open_database(&database_path)?;
    run_integrity_check(&database)?;
    apply_pending_migrations(&mut database, clock.now_ms())?;
    verify_supported_schema(&database)?;
    verify_expected_tables(&database)?;

    let loaded = settings_repo::load_or_create(&database, clock.now_ms())?;
    for warning in &loaded.warnings {
        tracing::warn!(warning = %warning, "settings needed a safe fallback");
    }

    tracing::info!(
        database = %database_path.display(),
        "database ready"
    );
    run_gui(database, loaded.settings, loaded.warnings, dirs)
}

fn run_gui(
    database: rusqlite::Connection,
    settings: AppSettings,
    startup_warnings: Vec<String>,
    dirs: personal_os::storage::paths::AppDirs,
) -> Result<(), AppError> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("personal-os")
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([480.0, 360.0])
        .with_title("Personal OS");

    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/personal-os.png"))
    {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    } else {
        tracing::warn!("embedded application icon could not be decoded");
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Personal OS",
        options,
        Box::new(move |_creation_context| {
            Ok(Box::new(
                PersonalOsApp::new(AppServices::new(database), settings, startup_warnings)
                    .with_data_dirs(dirs),
            ))
        }),
    )
    .map_err(|error| AppError::Startup(format!("the desktop window could not be created: {error}")))
}
