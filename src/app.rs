use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use rusqlite::Connection;

use crate::app_state::AppState;
use crate::domain::settings::{AppSettings, RgbColor, ThemeMode};
use crate::errors::to_user_message;
use crate::infrastructure::backup::restore::{create_local_encrypted_backup, restore_from_file};
use crate::infrastructure::backup::worker::{
    BackupWorkerMessage, start_local_backup_job, start_local_restore_job,
};
use crate::infrastructure::clock::{Clock, SystemClock};
use crate::infrastructure::telegram::client::{
    download_encrypted_backup, test_connection, upload_encrypted_backup,
};
use crate::infrastructure::telegram::transport::UreqTelegramTransport;
use crate::ui::feedback::{Feedback, FeedbackTone};
use crate::ui::settings::BackupAction;
use crate::ui::theme;

/// Long-lived application services. Phase 0 only needs the database handle;
/// feature services will be composed here in later phases.
pub struct AppServices {
    database: Connection,
}

impl AppServices {
    pub fn new(database: Connection) -> Self {
        Self { database }
    }

    pub fn database(&self) -> &Connection {
        &self.database
    }

    pub fn database_mut(&mut self) -> &mut Connection {
        &mut self.database
    }
}

/// eframe application shell.
pub struct PersonalOsApp {
    services: AppServices,
    state: AppState,
    applied_theme: Option<(ThemeMode, RgbColor)>,
    next_job_id: u64,
    active_job: Option<(u64, Receiver<BackupWorkerMessage>)>,
}

impl PersonalOsApp {
    pub fn new(
        services: AppServices,
        settings: AppSettings,
        startup_warnings: Vec<String>,
    ) -> Self {
        Self {
            services,
            state: AppState::new(settings, startup_warnings),
            applied_theme: None,
            next_job_id: 1,
            active_job: None,
        }
    }

    pub fn with_data_dirs(mut self, dirs: crate::storage::paths::AppDirs) -> Self {
        self.state = self.state.with_data_dirs(dirs);
        self
    }

    pub fn services(&self) -> &AppServices {
        &self.services
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    fn sync_theme(&mut self, context: &egui::Context) {
        let key = (self.state.settings.theme_mode, self.state.settings.accent);
        if self.applied_theme != Some(key) {
            theme::apply_theme(context, &self.state.settings);
            self.applied_theme = Some(key);
        }
    }
}

impl PersonalOsApp {
    fn dispatch_pending_backup_action(&mut self) {
        let Some(action) = self.state.settings_ui.pending_action.take() else {
            return;
        };
        if self.active_job.is_some() {
            return;
        }
        let Some(dirs) = self.state.data_dirs.clone() else {
            return;
        };

        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.wrapping_add(1);
        self.state.settings_ui.backup_in_progress = true;
        self.state.settings_ui.backup_status = Some("Starting job...".to_owned());

        let now_ms = SystemClock.now_ms();
        let rx = match action {
            BackupAction::CreateLocal { passphrase } => {
                let target = dirs
                    .backups_dir()
                    .join(format!("personal-os-{now_ms}.posbackup"));
                start_local_backup_job(job_id, dirs.database_path(), target, passphrase)
            }
            BackupAction::RestoreLocal {
                backup_path,
                passphrase,
            } => {
                let safety = dirs
                    .backups_dir()
                    .join(format!("safety-before-restore-{now_ms}.posbackup"));
                start_local_restore_job(
                    job_id,
                    backup_path,
                    passphrase,
                    dirs.database_path(),
                    Some(safety),
                    now_ms,
                )
            }
            BackupAction::TelegramTest { token } => {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let _ = tx.send(BackupWorkerMessage::Started { job_id });
                    let transport = UreqTelegramTransport::default();
                    match test_connection(&transport, &token) {
                        Ok(info) => {
                            let _ = tx.send(BackupWorkerMessage::Succeeded {
                                job_id,
                                summary: format!("Connected to Telegram bot @{}", info.username),
                                file_path: None,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(BackupWorkerMessage::Failed {
                                job_id,
                                message: to_user_message(&err).detail,
                            });
                        }
                    }
                });
                rx
            }
            BackupAction::TelegramUpload {
                token,
                chat_id,
                passphrase,
            } => {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let _ = tx.send(BackupWorkerMessage::Started { job_id });
                    let backup_path = dirs
                        .backups_dir()
                        .join(format!("personal-os-{now_ms}.posbackup"));
                    if let Err(err) = create_local_encrypted_backup(
                        &dirs.database_path(),
                        &backup_path,
                        &passphrase,
                    ) {
                        let _ = tx.send(BackupWorkerMessage::Failed {
                            job_id,
                            message: to_user_message(&err).detail,
                        });
                        return;
                    }
                    let transport = UreqTelegramTransport::default();
                    match upload_encrypted_backup(&transport, &token, &chat_id, &backup_path) {
                        Ok(uploaded) => {
                            let _ = tx.send(BackupWorkerMessage::Succeeded {
                                job_id,
                                summary: format!(
                                    "Uploaded encrypted backup (file_id: {})",
                                    uploaded.file_id
                                ),
                                file_path: Some(backup_path),
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(BackupWorkerMessage::Failed {
                                job_id,
                                message: to_user_message(&err).detail,
                            });
                        }
                    }
                });
                rx
            }
            BackupAction::TelegramDownload {
                token,
                file_id,
                passphrase,
            } => {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let _ = tx.send(BackupWorkerMessage::Started { job_id });
                    let dl_path = dirs
                        .backups_dir()
                        .join(format!("telegram-download-{now_ms}.posbackup"));
                    let safety = dirs
                        .backups_dir()
                        .join(format!("safety-before-restore-{now_ms}.posbackup"));
                    let transport = UreqTelegramTransport::default();
                    if let Err(err) =
                        download_encrypted_backup(&transport, &token, &file_id, &dl_path)
                    {
                        let _ = tx.send(BackupWorkerMessage::Failed {
                            job_id,
                            message: to_user_message(&err).detail,
                        });
                        return;
                    }
                    match restore_from_file(
                        &dl_path,
                        &passphrase,
                        &dirs.database_path(),
                        Some(&safety),
                        now_ms,
                    ) {
                        Ok(info) => {
                            let _ = tx.send(BackupWorkerMessage::Succeeded {
                                job_id,
                                summary: format!(
                                    "Downloaded & restored database (schema v{})",
                                    info.restored_schema_version
                                ),
                                file_path: info.safety_backup_path,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(BackupWorkerMessage::Failed {
                                job_id,
                                message: to_user_message(&err).detail,
                            });
                        }
                    }
                });
                rx
            }
        };

        self.active_job = Some((job_id, rx));
    }

    fn poll_worker_messages(&mut self, ctx: &egui::Context) {
        let Some((active_id, rx)) = self.active_job.take() else {
            return;
        };
        let mut keep_running = true;
        loop {
            match rx.try_recv() {
                Ok(msg) => {
                    ctx.request_repaint();
                    match msg {
                        BackupWorkerMessage::Started { job_id } if job_id == active_id => {}
                        BackupWorkerMessage::Progress { job_id, stage } if job_id == active_id => {
                            self.state.settings_ui.backup_status = Some(stage);
                        }
                        BackupWorkerMessage::Succeeded {
                            job_id, summary, ..
                        } if job_id == active_id => {
                            self.state.settings_ui.backup_in_progress = false;
                            self.state.settings_ui.backup_status = Some(summary.clone());
                            self.state.settings_ui.feedback = Some(Feedback {
                                tone: FeedbackTone::Success,
                                message: summary,
                            });
                            keep_running = false;
                        }
                        BackupWorkerMessage::Failed { job_id, message } if job_id == active_id => {
                            self.state.settings_ui.backup_in_progress = false;
                            self.state.settings_ui.backup_status = Some(message.clone());
                            self.state.settings_ui.feedback = Some(Feedback {
                                tone: FeedbackTone::Error,
                                message,
                            });
                            keep_running = false;
                        }
                        _ => {}
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if keep_running {
                        self.state.settings_ui.backup_in_progress = false;
                        self.state.settings_ui.feedback = Some(Feedback {
                            tone: FeedbackTone::Error,
                            message: "Background job ended unexpectedly.".to_owned(),
                        });
                    }
                    keep_running = false;
                    break;
                }
            }
        }
        if keep_running {
            self.active_job = Some((active_id, rx));
        }
    }
}

impl eframe::App for PersonalOsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.sync_theme(ui.ctx());
        self.poll_worker_messages(ui.ctx());
        {
            let mut services = crate::services::ServiceContext::new(self.services.database_mut());
            crate::ui::layout::render_app_shell(ui, &mut self.state, &mut services);
        }
        self.dispatch_pending_backup_action();
    }
}
