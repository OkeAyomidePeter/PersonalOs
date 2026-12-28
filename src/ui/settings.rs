use std::path::PathBuf;

use zeroize::Zeroizing;

use crate::domain::settings::{AppSettings, RgbColor, ThemeMode};
use crate::errors::to_user_message;
use crate::infrastructure::clock::SystemClock;
use crate::services::{ServiceContext, settings_service};
use crate::storage::migrations::SUPPORTED_SCHEMA_VERSION;
use crate::storage::paths::AppDirs;
use crate::ui::feedback::{Feedback, FeedbackTone};
use crate::ui::theme::{ThemeTokens, apply_theme};

const ACCENT_PRESETS: &[(&str, &str)] = &[
    ("Default Blue", "#6B91FF"),
    ("Emerald", "#58A982"),
    ("Amber", "#D6A34D"),
    ("Coral", "#E16B70"),
    ("Violet", "#8B7BFF"),
    ("Sky", "#38BDF8"),
];

#[derive(Debug, Clone)]
pub enum BackupAction {
    CreateLocal {
        passphrase: Zeroizing<String>,
    },
    RestoreLocal {
        backup_path: PathBuf,
        passphrase: Zeroizing<String>,
    },
    TelegramTest {
        token: Zeroizing<String>,
    },
    TelegramUpload {
        token: Zeroizing<String>,
        chat_id: String,
        passphrase: Zeroizing<String>,
    },
    TelegramDownload {
        token: Zeroizing<String>,
        file_id: String,
        passphrase: Zeroizing<String>,
    },
}

#[derive(Debug, Clone)]
pub struct SettingsUi {
    pub custom_accent_input: String,
    pub feedback: Option<Feedback>,
    pub backup_passphrase: String,
    pub restore_file_path: String,
    pub backup_in_progress: bool,
    pub backup_status: Option<String>,
    pub telegram_token_input: String,
    pub telegram_chat_id: String,
    pub telegram_file_id: String,
    pub telegram_token_saved: bool,
    pub pending_action: Option<BackupAction>,
}

impl SettingsUi {
    pub fn from_settings(settings: &AppSettings) -> Self {
        Self {
            custom_accent_input: settings.accent.to_hex(),
            feedback: None,
            backup_passphrase: String::new(),
            restore_file_path: String::new(),
            backup_in_progress: false,
            backup_status: None,
            telegram_token_input: String::new(),
            telegram_chat_id: String::new(),
            telegram_file_id: String::new(),
            telegram_token_saved: false,
            pending_action: None,
        }
    }
}

pub fn render_settings(
    ui: &mut egui::Ui,
    settings_ui: &mut SettingsUi,
    settings: &mut AppSettings,
    data_dirs: Option<&AppDirs>,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
    on_restart_onboarding: &mut bool,
) {
    ui.heading("Settings");
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("Appearance, XP visibility, local data locations, and diagnostics.")
            .color(tokens.text_muted),
    );
    ui.add_space(12.0);

    if let Some(fb) = &settings_ui.feedback {
        let color = match fb.tone {
            FeedbackTone::Success => tokens.success,
            FeedbackTone::Error => tokens.danger,
        };
        ui.colored_label(color, &fb.message);
        ui.add_space(8.0);
    }

    // 1. Appearance
    ui.label(egui::RichText::new("Appearance").strong());
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Theme mode:");
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let selected = settings.theme_mode == mode;
            if ui.selectable_label(selected, mode.label()).clicked() && !selected {
                apply_theme_change(
                    ui.ctx(),
                    settings_ui,
                    settings,
                    services,
                    mode,
                    &settings.accent.to_hex(),
                );
            }
        }
    });

    ui.add_space(8.0);
    ui.label("Accent colour presets:");
    ui.horizontal_wrapped(|ui| {
        for (name, hex) in ACCENT_PRESETS {
            let is_current = settings.accent.to_hex().eq_ignore_ascii_case(hex);
            let label = if is_current {
                format!("{name} (active)")
            } else {
                (*name).to_owned()
            };
            if ui.selectable_label(is_current, label).clicked() {
                apply_theme_change(
                    ui.ctx(),
                    settings_ui,
                    settings,
                    services,
                    settings.theme_mode,
                    hex,
                );
            }
        }
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label("Custom accent colour:");
        let mut rgb = [settings.accent.r, settings.accent.g, settings.accent.b];
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            let hex = RgbColor::new(rgb[0], rgb[1], rgb[2]).to_hex();
            apply_theme_change(
                ui.ctx(),
                settings_ui,
                settings,
                services,
                settings.theme_mode,
                &hex,
            );
        }
    });
    ui.label(
        egui::RichText::new(format!(
            "Current accent: {} (foreground contrast automatically adjusted)",
            settings.accent.to_hex()
        ))
        .small()
        .color(tokens.text_muted),
    );

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(12.0);

    // 2. Behaviour
    ui.label(egui::RichText::new("Behaviour").strong());
    ui.add_space(6.0);
    let mut xp_enabled = settings.xp_enabled;
    if ui
        .checkbox(&mut xp_enabled, "Show XP balance and events")
        .changed()
    {
        match settings_service::set_xp_enabled(services.db(), xp_enabled, &SystemClock) {
            Ok(updated) => {
                *settings = updated;
                settings_ui.feedback = Some(Feedback {
                    tone: FeedbackTone::Success,
                    message: if xp_enabled {
                        "XP display enabled.".to_owned()
                    } else {
                        "XP display hidden. Existing XP history is preserved.".to_owned()
                    },
                });
            }
            Err(err) => {
                settings_ui.feedback = Some(Feedback {
                    tone: FeedbackTone::Error,
                    message: to_user_message(&err).detail,
                });
            }
        }
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(12.0);

    // 3. Data & Local Encrypted Backup
    ui.label(egui::RichText::new("Data & Encrypted Backup").strong());
    ui.add_space(6.0);
    if let Some(dirs) = data_dirs {
        ui.label(format!("Database: {}", dirs.database_path().display()));
        ui.label(format!("Backups folder: {}", dirs.backups_dir().display()));
        ui.label(format!("Logs folder: {}", dirs.logs_dir().display()));
        ui.add_space(6.0);
        if ui.button("Open data folder").clicked()
            && let Err(err) = open_folder_in_os(&dirs.data_dir)
        {
            settings_ui.feedback = Some(Feedback {
                tone: FeedbackTone::Error,
                message: format!("Could not open data folder: {err}"),
            });
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let lbl = ui.label("Backup passphrase");
            ui.add(
                egui::TextEdit::singleline(&mut settings_ui.backup_passphrase)
                    .password(true)
                    .hint_text("Required for encrypt/decrypt"),
            )
            .labelled_by(lbl.id);
        });
        ui.horizontal(|ui| {
            let lbl = ui.label("Restore file path");
            ui.add(
                egui::TextEdit::singleline(&mut settings_ui.restore_file_path)
                    .hint_text("/path/to/backup.posbackup"),
            )
            .labelled_by(lbl.id);
        });
        ui.horizontal_wrapped(|ui| {
            let busy = settings_ui.backup_in_progress;
            if ui
                .add_enabled(!busy, egui::Button::new("Create encrypted backup"))
                .clicked()
            {
                let pass = Zeroizing::new(std::mem::take(&mut settings_ui.backup_passphrase));
                settings_ui.pending_action = Some(BackupAction::CreateLocal { passphrase: pass });
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Restore from file"))
                .clicked()
            {
                let pass = Zeroizing::new(std::mem::take(&mut settings_ui.backup_passphrase));
                let path = PathBuf::from(settings_ui.restore_file_path.trim());
                settings_ui.pending_action = Some(BackupAction::RestoreLocal {
                    backup_path: path,
                    passphrase: pass,
                });
            }
        });
        if let Some(status) = &settings_ui.backup_status {
            ui.label(egui::RichText::new(status).small().color(tokens.text_muted));
        }
    } else {
        ui.label(
            egui::RichText::new("Data paths are managed by the active session.")
                .color(tokens.text_muted),
        );
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(12.0);

    // 4. Telegram
    ui.label(egui::RichText::new("Telegram Backup").strong());
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(
            "Optional. Backups are encrypted locally before upload; tokens are stored in the OS keyring.",
        )
        .small()
        .color(tokens.text_muted),
    );
    ui.horizontal(|ui| {
        let lbl = ui.label("Bot token");
        ui.add(
            egui::TextEdit::singleline(&mut settings_ui.telegram_token_input)
                .password(true)
                .hint_text(if settings_ui.telegram_token_saved {
                    "Saved in OS keyring (enter to replace)"
                } else {
                    "Enter Telegram bot token"
                }),
        )
        .labelled_by(lbl.id);
        if ui.button("Save token").clicked() {
            let token = std::mem::take(&mut settings_ui.telegram_token_input);
            let store = crate::infrastructure::secret_store::OsKeyringSecretStore;
            match crate::infrastructure::telegram::credentials::store_bot_token(&store, &token) {
                Ok(()) => {
                    settings_ui.telegram_token_saved = true;
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Success,
                        message: "Telegram bot token saved to OS keyring.".to_owned(),
                    });
                }
                Err(err) => {
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Error,
                        message: to_user_message(&err).detail,
                    });
                }
            }
        }
    });
    ui.horizontal(|ui| {
        let lbl = ui.label("Chat ID");
        ui.add(
            egui::TextEdit::singleline(&mut settings_ui.telegram_chat_id)
                .hint_text("Target Telegram chat ID"),
        )
        .labelled_by(lbl.id);
    });
    ui.horizontal(|ui| {
        let lbl = ui.label("File ID (for download)");
        ui.add(
            egui::TextEdit::singleline(&mut settings_ui.telegram_file_id)
                .hint_text("Recorded file_id"),
        )
        .labelled_by(lbl.id);
    });
    if data_dirs.is_some() {
        let busy = settings_ui.backup_in_progress;
        ui.horizontal_wrapped(|ui| {
            let resolve_token = |input: &str| -> Option<Zeroizing<String>> {
                if !input.trim().is_empty() {
                    Some(Zeroizing::new(input.trim().to_owned()))
                } else {
                    let store = crate::infrastructure::secret_store::OsKeyringSecretStore;
                    crate::infrastructure::telegram::credentials::load_bot_token(&store)
                        .ok()
                        .flatten()
                }
            };
            if ui
                .add_enabled(!busy, egui::Button::new("Test connection"))
                .clicked()
            {
                if let Some(token) = resolve_token(&settings_ui.telegram_token_input) {
                    settings_ui.pending_action = Some(BackupAction::TelegramTest { token });
                } else {
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Error,
                        message: "No Telegram bot token found in input or OS keyring.".to_owned(),
                    });
                }
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Upload encrypted backup"))
                .clicked()
            {
                if let Some(token) = resolve_token(&settings_ui.telegram_token_input) {
                    let pass = Zeroizing::new(std::mem::take(&mut settings_ui.backup_passphrase));
                    settings_ui.pending_action = Some(BackupAction::TelegramUpload {
                        token,
                        chat_id: settings_ui.telegram_chat_id.clone(),
                        passphrase: pass,
                    });
                } else {
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Error,
                        message: "No Telegram bot token found in input or OS keyring.".to_owned(),
                    });
                }
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Download & restore"))
                .clicked()
            {
                if let Some(token) = resolve_token(&settings_ui.telegram_token_input) {
                    let pass = Zeroizing::new(std::mem::take(&mut settings_ui.backup_passphrase));
                    settings_ui.pending_action = Some(BackupAction::TelegramDownload {
                        token,
                        file_id: settings_ui.telegram_file_id.clone(),
                        passphrase: pass,
                    });
                } else {
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Error,
                        message: "No Telegram bot token found in input or OS keyring.".to_owned(),
                    });
                }
            }
        });
    }

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(12.0);

    // 5. About
    ui.label(egui::RichText::new("About").strong());
    ui.add_space(6.0);
    ui.label(format!(
        "Personal OS version: {}",
        env!("CARGO_PKG_VERSION")
    ));
    ui.label(format!(
        "Database schema version: {SUPPORTED_SCHEMA_VERSION}"
    ));
    ui.add_space(8.0);
    if ui.button("Restart onboarding guide").clicked() {
        *on_restart_onboarding = true;
    }
}

fn apply_theme_change(
    ctx: &egui::Context,
    settings_ui: &mut SettingsUi,
    settings: &mut AppSettings,
    services: &ServiceContext<'_>,
    mode: ThemeMode,
    accent_hex: &str,
) {
    match RgbColor::parse_hex(accent_hex) {
        Ok(parsed) => {
            let canonical = parsed.to_hex();
            match settings_service::save_theme(services.db(), mode, &canonical, &SystemClock) {
                Ok(updated) => {
                    *settings = updated.clone();
                    settings_ui.custom_accent_input = canonical;
                    apply_theme(ctx, &updated);
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Success,
                        message: "Appearance settings saved.".to_owned(),
                    });
                }
                Err(err) => {
                    settings_ui.feedback = Some(Feedback {
                        tone: FeedbackTone::Error,
                        message: to_user_message(&err).detail,
                    });
                }
            }
        }
        Err(err) => {
            settings_ui.feedback = Some(Feedback {
                tone: FeedbackTone::Error,
                message: to_user_message(&err.into()).detail,
            });
        }
    }
}

fn open_folder_in_os(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(path).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}
