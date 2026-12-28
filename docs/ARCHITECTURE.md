# Architecture & Technical Reference

This document is the engineering reference for **Personal OS**—covering system layers, module responsibilities, data flow, the complete SQLite schema, security and backup cryptography, error handling, and testing.

For product behaviour and visual design, see [`PRODUCT_AND_DESIGN.md`](PRODUCT_AND_DESIGN.md). For builds and packaging, see [`BUILDING_AND_DISTRIBUTION.md`](BUILDING_AND_DISTRIBUTION.md).

---

## 1. Executive Summary

Personal OS is a single-binary, single-user Rust desktop application built on **egui / eframe `0.38.0`** and **bundled SQLite (`rusqlite 0.43.0`)**.

Key architectural traits:

- **Zero `unsafe` code:** `#![forbid(unsafe_code)]` is set at the crate root ([`src/lib.rs`](../src/lib.rs), [`src/main.rs`](../src/main.rs)).
- **Strict layering:** Domain logic has zero dependency on `egui` or `rusqlite`. UI modules never import `rusqlite::Connection`; they talk to services through an opaque [`ServiceContext`](../src/services/mod.rs).
- **Synchronous core + bounded background worker:** Normal reads and writes run synchronously against local SQLite (fast, predictable, zero async runtime overhead). Slow backup/restore and Telegram HTTP jobs run on spawned worker threads communicating over `std::sync::mpsc`.
- **Single source of truth:** Ordinary bundled SQLite (WAL mode, `synchronous = FULL`, `foreign_keys = ON`, `trusted_schema = OFF`). Encryption happens at the backup boundary (`.posbackup`), not with SQLCipher.
- **No network except explicit Telegram backup:** Optional Bot API integration using `ureq`, with tokens stored in the OS keyring (`keyring`).

---

## 2. High-Level Architecture

```mermaid
flowchart TB
    Main["src/main.rs<br/>(dirs, logging, DB open,<br/>integrity check, migrations,<br/>eframe::run_native)"] --> App["src/app.rs<br/>(PersonalOsApp: theme sync,<br/>worker polling, eframe::App)"]

    App --> UI["src/ui/*<br/>(layout, pages, components,<br/>theme, 12x12 pixel icons,<br/>Time Horizon viewport)"]
    App --> Worker["Background Threads<br/>(mpsc::channel for backup,<br/>restore & Telegram I/O)"]

    UI -->|"ServiceContext (opaque)"| Services["src/services/*<br/>(use cases, transactions,<br/>cross-entity orchestration)"]
    Services --> Domain["src/domain/*<br/>(pure entities, validation,<br/>rubric model, enums, UUIDs)"]
    Services --> Repos["src/storage/repositories/*<br/>(parameterised SQL only)"]
    Repos --> SQLite[("SQLite WAL DB<br/>~/.personal_os/personal_os.sqlite3")]

    Worker --> Backup["src/infrastructure/backup/*<br/>(SQLite snapshot, Argon2id,<br/>XChaCha20-Poly1305, restore)"]
    Worker --> TG["src/infrastructure/telegram/*<br/>(ureq transport, Bot API client)"]
    UI -.->|"rfd native dialogs"| OS["OS Services<br/>(file picker, keyring, folder open)"]
    TG --> OS
    Backup --> SQLite
```

### Dependency Rules

| Layer | May import | Must NOT import |
| --- | --- | --- |
| `src/domain/` | `chrono`, `uuid`, `serde`, `serde_json`, `errors` | `egui`, `eframe`, `rusqlite`, `ureq`, `rfd` |
| `src/storage/` | `rusqlite`, `domain`, `errors`, `directories` | `egui`, `eframe`, UI modules |
| `src/services/` | `domain`, `storage`, `infrastructure::clock`, `errors` | `egui`, `eframe`, UI rendering |
| `src/infrastructure/` | `rusqlite` (snapshot only), `argon2`, `chacha20poly1305`, `zeroize`, `ureq`, `keyring`, `tracing` | `egui`, `eframe`, UI modules |
| `src/ui/` | `egui`, `eframe`, `rfd`, `domain`, `services` (via `ServiceContext`), `errors` | `rusqlite` directly, raw SQL |

---

## 3. Module Map

| Path | Responsibility |
| --- | --- |
| [`src/main.rs`](../src/main.rs) | Resolves `~/.personal_os/`, creates dirs, initialises logging, opens DB, runs integrity check & migrations, loads settings, launches `eframe` with `with_app_id("personal-os")` and embedded PNG icon. Displays `rfd::MessageDialog` on fatal startup errors. |
| [`src/app.rs`](../src/app.rs) | Holds `AppServices` (`rusqlite::Connection`), `AppState`, cached theme key, and active `mpsc` backup/Telegram job handle. Dispatches pending backup actions and polls worker messages every frame. |
| [`src/app_state.rs`](../src/app_state.rs) | Root UI state holding active `Page`, loaded `AppSettings`, startup warnings, per-page UI state (`capabilities`, `knowledge`, `techniques`, `development`, `engagement`, `history`, `map`, `settings_ui`, `onboarding`, `time_horizon`), and modal flags. |
| [`src/errors.rs`](../src/errors.rs) | Typed `AppError` hierarchy (`Validation`, `Storage`, `Paths`, `DataFormat`, `UnsupportedSchema`, `MigrationState`, `Startup`, `NotFound`, `Backup`, `Integration`, `Internal`) plus `to_user_message(&AppError)`. |
| `src/domain/` | 15 pure modules: `attribute`, `competency` (including `RubricDefinition`, `CompetencyLevel`, `DisplayedCompetencyLevel`), `knowledge`, `technique`, `assessment`, `evidence`, `objective`, `project`, `review`, `engagement`, `progression` (XP constants & balance math), `settings` (`RgbColor`, `ThemeMode`, `AppSettings`), `enums`, `ids` (`EntityId` UUID v4), `text` (shared length/trim validators). |
| `src/storage/` | `paths.rs` (`AppDirs` under `~/.personal_os/`), `connection.rs` (PRAGMAs, `quick_check`, private file permissions), `migrations.rs` (transactional forward-only runner + consistency verifier), and 14 repositories under `repositories/`. |
| `src/services/` | 15 service modules + opaque `ServiceContext`: `attribute_service`, `competency_service`, `knowledge_service`, `technique_service`, `assessment_service` (including transactional `record_assessment_with_evidence`), `evidence_service`, `objective_service`, `project_service` (incl. `list_projects_for_knowledge`), `review_service` (incl. `list_reviews_for_competency`), `engagement_service` (incl. `list_sessions_for_competency` / `list_sessions_for_objective`), `progression_service`, `search_service`, `settings_service`, `time_horizon_service`, `map_service`, `validation`. |
| `src/infrastructure/` | `clock.rs` (`Clock` trait, `SystemClock`, `FixedClock`), `logging.rs` (2 MiB rotating file logger with `0o600` mode + stderr fallback), `secret_store.rs` (`SecretStore` trait + `OsKeyringSecretStore`), `backup/` (`format`, `encryption`, `snapshot`, `validation`, `restore`, `worker`), `telegram/` (`transport` trait + `UreqTelegramTransport`, `client`, `credentials`). |
| `src/ui/` | `layout.rs`, `navigation.rs`, `theme.rs`, `icons.rs`, `labels.rs`, `feedback.rs`, `onboarding.rs`, `help.rs`, `capabilities.rs`, `map.rs`, `knowledge.rs`, `techniques.rs`, `development.rs`, `engagement.rs`, `history.rs`, `settings.rs`, `time_horizon.rs`, and `components/`. |

---

## 4. Application Lifecycle & Data Flow

1. **Startup ([`src/main.rs`](../src/main.rs)):**
   - `resolve_app_dirs()` locates `~/.personal_os/` (falling back to `directories::ProjectDirs::from("com", "PersonalOS", "personal-os")` if no home dir is available).
   - `ensure_app_dirs()` creates `backups/`, `files/`, `logs/`, `cache/`.
   - `logging::init()` opens `~/.personal_os/logs/personal-os.log` (mode `0o600` on Unix, rotates at 2 MiB keeping one `.log.1` file, falls back to stderr).
   - `open_database()` opens `personal_os.sqlite3`, applies & **verifies** mandatory PRAGMAs (`foreign_keys = ON`, `busy_timeout = 5000`, `trusted_schema = OFF`, `journal_mode = WAL`, `synchronous = FULL`), and tightens file permissions on Unix.
   - `run_integrity_check()` runs `PRAGMA quick_check` (reports corruption without modifying the file).
   - `apply_pending_migrations()` verifies `schema_migrations` vs `PRAGMA user_version` and runs any unapplied SQL files inside transactions.
   - `verify_supported_schema()` and `verify_expected_tables()` confirm schema completeness.
   - `settings_repo::load_or_create()` loads settings (applying in-memory safe fallbacks if persisted values are invalid, never silently overwriting the DB).
   - `eframe::run_native()` starts the window with `min_inner_size = [480, 360]`, `app_id = "personal-os"`, and the embedded `256×256` PNG icon.

2. **Frame loop ([`src/app.rs`](../src/app.rs)):**
   - `sync_theme()` installs bundled fonts (`AtkinsonHyperlegible`, `PixelifySans`) and applies `egui::Style` **only** when `(theme_mode, accent)` changes.
   - `poll_worker_messages()` drains non-blocking `mpsc::Receiver<BackupWorkerMessage>` events and requests repaint while updates arrive.
   - `render_app_shell()` wraps `self.services.database_mut()` in an opaque `ServiceContext`, renders header/sidebar/page/modals/Time Horizon viewport, and records any pending backup/Telegram action.
   - `dispatch_pending_backup_action()` spawns at most one concurrent worker thread (`if self.active_job.is_some() { return; }`).

3. **Service write path:**
   UI event → validates input & builds domain draft → calls `services::*_service::*(&mut ServiceContext.db(), ...)` → service re-validates → opens SQLite transaction when multiple rows change (e.g., `record_assessment_with_evidence`, `project_service::complete_project`, `review_service::create_review`) → repository executes parameterised SQL → returns typed `Result<T, AppError>` → UI refreshes state and shows actionable `Feedback`.

---

## 5. SQLite Schema & Persistence

All identifiers are **UUID v4 strings** (`EntityId`). All timestamps are **UTC Unix milliseconds** (`INTEGER`). Dates (where calendar dates are required) are strict `YYYY-MM-DD` text.

There are **5 forward-only migrations** in `migrations/`:

| Migration | Summary |
| --- | --- |
| `0001_initial_schema.sql` | Core 22 tables for capabilities, knowledge, techniques, assessments, evidence, objectives, projects, XP, reviews, and `app_settings`. |
| `0002_knowledge_relation_symmetry.sql` | Adds `symmetric` flag (`0`/`1`) to `knowledge_relations`. |
| `0003_add_engagement.sql` | Adds `engagement_sessions` (partial unique index enforces max 1 `active` session) and `engagement_session_factors`. |
| `0004_add_backup_history.sql` | Adds `backup_history` metadata table (never stores secrets or passphrases). |
| `0005_add_onboarding_flag.sql` | Adds `onboarding_completed` flag (`0`/`1`) to `app_settings`. |

In addition, `src/storage/migrations.rs` manages a 26th table, `schema_migrations`, mirrored in `PRAGMA user_version`. Databases created by a *newer* binary (`user_version > SUPPORTED_SCHEMA_VERSION`) are explicitly rejected rather than partially migrated.

### Table Summary (26 tables)

- **Capabilities (4):** `attributes`, `competencies`, `attribute_competencies`, `competency_relations`
- **Knowledge (3):** `knowledge_items`, `knowledge_relations`, `knowledge_competencies`
- **Methods (3):** `techniques`, `technique_competencies`, `technique_trials`
- **Assessments & Proof (3):** `assessments`, `evidence`, `assessment_evidence`
- **Development (5):** `objectives`, `objective_competencies`, `projects`, `project_competencies`, `project_knowledge`
- **History & Progression (3):** `xp_events` (unique index `idx_xp_events_source_once` prevents duplicate awards), `reviews`, `review_competencies`
- **Engagement (2):** `engagement_sessions`, `engagement_session_factors`
- **App & Metadata (3):** `app_settings`, `backup_history`, `schema_migrations`

### Key Domain Relationships (ER Overview)

```mermaid
erDiagram
    attributes ||--o{ attribute_competencies : groups
    competencies ||--o{ attribute_competencies : belongs_to
    competencies ||--o{ competency_relations : links
    competencies ||--o{ knowledge_competencies : supported_by
    knowledge_items ||--o{ knowledge_competencies : supports
    knowledge_items ||--o{ knowledge_relations : relates
    competencies ||--o{ technique_competencies : developed_by
    techniques ||--o{ technique_competencies : targets
    techniques ||--o{ technique_trials : records
    competencies ||--o{ assessments : evaluated_by
    assessments ||--o{ assessment_evidence : backed_by
    evidence ||--o{ assessment_evidence : supports
    competencies ||--o{ objective_competencies : advances
    objectives ||--o{ objective_competencies : targets
    competencies ||--o{ project_competencies : practiced_in
    projects ||--o{ project_competencies : exercises
    knowledge_items ||--o{ project_knowledge : informs
    projects ||--o{ project_knowledge : uses
    competencies ||--o{ review_competencies : reviewed_in
    reviews ||--o{ review_competencies : reflects_on
    objectives |o--o{ engagement_sessions : focuses
    competencies |o--o{ engagement_sessions : focuses
    engagement_sessions ||--o{ engagement_session_factors : uses
```

---

## 6. Key Design Decisions & Invariants

1. **Evidence-based competency level derivation:**
   Only the most recent non-voided `AssessmentKind::Demonstrated` assessment sets a skill's displayed level. Initial estimates (`Estimate`) remain labelled as estimates and never overwrite demonstrated levels. Voiding an assessment preserves it with `is_voided = 1`, `void_reason`, and `voided_at_ms`.
2. **Immutable rubric snapshots:**
   `assessments.rubric_snapshot_json` is owned by `assessment_service` and copied from the skill's `rubric_json` at recording time. Editing the skill's current rubric never mutates historical assessments.
3. **XP independence & idempotency:**
   `xp_events` tracks participation only and is never read when calculating competency levels. `progression_service::award_once` enforces uniqueness on `(source_type, source_id, event_type)` and skips awards when `xp_enabled = 0`.
4. **No SQLCipher; encrypted backup envelope:**
   Local SQLite stays plain so standard tools and `rusqlite`'s `bundled` + `backup` features remain simple and reliable. Files leaving the machine (or saved as `.posbackup`) are always encrypted.
5. **Deterministic Map neighbourhood:**
   [`src/services/map_service.rs`](../src/services/map_service.rs) builds a bounded read-only neighbourhood around a focused skill (`depth = 1` direct links, `depth = 2` adds sibling skills sharing a strength area and proof linked to assessments). `list_focus_skills()` supplies the toolbar picker; `show_archived` filters consistently across all node types; assessments cap at 6 with `truncated_assessments` reported to the UI.
6. **File storage outside SQLite:**
   Attached files stay on disk (with `~/.personal_os/files/` created by `ensure_app_dirs`), and `evidence` stores only `local_file_path` metadata so large files never bloat SQLite. Missing files produce warnings rather than deleting evidence records.
7. **Synchronous core over async runtime:**
   Avoids `tokio` and `Arc<Mutex<...>>` complexity for local SQLite reads/writes while using bounded `std::thread::spawn` + `mpsc::channel` solely for slow backup and network operations.

---

## 7. Security, Backup Format & Telegram Integration

### Encrypted `.posbackup` Format (`src/infrastructure/backup/`)

Implemented in [`format.rs`](../src/infrastructure/backup/format.rs), [`encryption.rs`](../src/infrastructure/backup/encryption.rs), and [`restore.rs`](../src/infrastructure/backup/restore.rs):

- **Header (72 bytes, authenticated as AEAD AAD):**
  - Magic: `POSBACKUP` (9 bytes)
  - Format version: `1` (`u16` LE)
  - KDF ID: `1` = Argon2id (`u8`)
  - KDF params: `memory_kib` (default `65536` = 64 MiB; accepted `8 MiB..=512 MiB`), `iterations` (default `3`; accepted `1..=20`), `parallelism` (default `1`; accepted `1..=16`)
  - Salt: 16 random bytes
  - Nonce: 24 random bytes (XChaCha20-Poly1305)
  - Ciphertext length: `u64` LE (includes 16-byte Poly1305 tag; max plaintext `256 MiB`)
- **Encryption:** Argon2id v0x13 derives a 32-byte key wrapped in `zeroize::Zeroizing`; XChaCha20-Poly1305 encrypts the consistent SQLite snapshot with the 72-byte header as AAD.
- **Backup verification:** `create_local_encrypted_backup()` decrypts its newly generated envelope *in memory* before renaming the temp file into place with restricted Unix permissions (`0o600`).
- **Restore flow:** Decrypts → validates SQLite integrity/schema → optionally writes a `safety-before-restore-<ts>.posbackup` archive → swaps file on disk.

```mermaid
sequenceDiagram
    participant UI as Settings UI
    participant App as PersonalOsApp
    participant W as Worker Thread
    participant DB as SQLite / Disk
    participant TG as Telegram Bot API

    UI->>App: pending_action = TelegramUpload
    App->>W: thread::spawn(job_id, token, chat_id, passphrase)
    W-->>App: Started
    W->>DB: create_sqlite_snapshot() (temp file)
    W->>W: Argon2id + XChaCha20-Poly1305 + round-trip verify
    W->>DB: Atomic write personal-os-<ts>.posbackup
    W->>TG: sendDocument (checks POSBACKUP magic first)
    TG-->>W: file_id
    W-->>App: Succeeded / Failed (via mpsc)
    App-->>UI: Poll updates status & Feedback banner
```

### Secrets & Telegram API (`src/infrastructure/telegram/`, `src/infrastructure/secret_store.rs`)

- **Bot token storage:** OS keyring under service name `com.PersonalOS.personal-os` via `keyring = "=4.2.0"`. Never written to SQLite, settings, or logs.
- **Passphrase handling:** Wrapped in `zeroize::Zeroizing<String>`; never persisted. Forgotten passphrases cannot be recovered.
- **Upload guard:** `upload_encrypted_backup()` refuses to send any file that does not start with the `POSBACKUP` magic bytes.
- **Download guard:** `download_encrypted_backup()` verifies `POSBACKUP` magic before writing to disk.
- **Endpoints:** `https://api.telegram.org` via `ureq = "=3.6.0"` (`getMe`, `sendDocument`, `getFile`, file download). Response caps: `1 MiB` JSON, `260 MiB` download.
- **Testability:** `TelegramTransport` trait allows fake transports in tests with zero live network access.

---

## 8. Key Dependencies

Pinned exactly in [`Cargo.toml`](../Cargo.toml):

| Crate | Version | Purpose |
| --- | --- | --- |
| `eframe` / `egui` | `=0.38.0` | Native windowing, `glow` renderer, AccessKit, Wayland/X11, UI |
| `rusqlite` | `=0.43.0` | Bundled SQLite + online backup API (`bundled`, `backup`) |
| `chrono` | `=0.4.45` | UTC timestamps, strict `YYYY-MM-DD` dates, Time Horizon calendar |
| `uuid` | `=1.29.3` | UUID v4 entity identifiers |
| `directories` | `=6.0.0` | Per-user home/app directory resolution |
| `serde` / `serde_json` | `=1.0.230` / `=1.0.149` | Structured rubric JSON and API payloads |
| `argon2` / `chacha20poly1305` / `rand` / `zeroize` | `=0.6.0` / `=0.11.0` / `=0.10.5` / `=1.9.2` | `.posbackup` KDF, AEAD, CSPRNG, secret zeroing |
| `ureq` | `=3.6.0` | Synchronous HTTPS client for Telegram Bot API |
| `keyring` | `=4.2.0` | OS credential store for Telegram bot token |
| `rfd` | `0.18.0` | Native file dialogs and fatal startup error dialog |
| `thiserror` / `tracing` / `tracing-subscriber` | `=2.0.21` / `=0.1.44` / `=0.3.23` | Typed errors and bounded rotated file logging |
| `egui_kittest` / `tempfile` *(dev)* | `=0.38.0` / `=3.27.0` | Headless UI interaction tests and isolated temp DBs |

---

## 9. Error Handling, Logging & Testing

- **Errors:** All production failures flow through `AppError` in [`src/errors.rs`](../src/errors.rs) and map via `to_user_message()` into a short title + actionable detail without leaking tokens or passphrases.
- **Logging:** Controlled by `RUST_LOG` (defaults to `personal_os=info,warn`), written to `~/.personal_os/logs/personal-os.log`, capped at `2 MiB` with one rotated backup (`personal-os.log.1`).
- **Tests:** 23 top-level integration/UI test files in `tests/` (using shared `tests/common/mod.rs`), covering bootstrap, migrations, every service & repository, backup/restore corruption & wrong-password paths, fake-transport Telegram client, Time Horizon date math, onboarding/help, functional model workflows, and `egui_kittest` UI interactions.

---

## 10. Known Technical Limitations

- **Live connection after restore:** `BackupAction::RestoreLocal` and `TelegramDownload` in [`src/app.rs`](../src/app.rs) replace `personal_os.sqlite3` on disk while `PersonalOsApp.services.database` stays open; the app should be restarted after restore (or `PersonalOsApp` updated to reopen the connection cleanly).
- **No automatic pre-migration safety backup:** `apply_pending_migrations()` runs inside SQLite transactions, but does not write a separate `.posbackup` file before migrating an existing DB.
- **Single-threaded backup slot:** At most one backup/Telegram job runs at a time (`self.active_job`).
- **Map cap:** Assessments per focused skill are capped at 6 in `map_service::build_neighborhood` (excess shown as `+N more assessments`), and `engagement_repo::list_by_column` caps at 50 rows.
- **`e2e_11` test font issue:** `tests/e2e11_theme_settings.rs` panics on frame 0 in `egui_kittest` because `PixelifySans` is not pre-registered before `build_ui_state` renders its initial pass.
- **No live file watcher or automated sync:** Local attached files are referenced by path; moving or deleting them leaves the evidence record intact with a missing-file warning.
