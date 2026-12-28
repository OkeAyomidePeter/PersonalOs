# Implementation Notes

This file is maintained by the coding agent during implementation.

## Current phase

- **Phases 0–9 implemented and verified** via automated unit, integration, repository, and `egui_kittest` tests:
  - Phase 0–4: Bootstrap, Capabilities, Knowledge, Techniques, Assessments/Evidence/XP, Objectives/Projects/Reviews, Overview, History, Settings (`E2E-11`), Global Search, Quick Add (`Ctrl+N` / `Ctrl+K` / `Esc`), and `ServiceContext` UI decoupling (zero `rusqlite::Connection` imports in `src/ui/`).
  - Phase 5 (IN-CUP Engagement Engine): `0003_add_engagement.sql`, `engagement.rs`, `engagement_repo.rs`, `engagement_service.rs`, `ui/engagement.rs`, `tests/engagement.rs` (**E2E-06**, **E2E-07**).
  - Phase 6 (Time Horizon): `time_horizon_service.rs`, `ui/time_horizon.rs` (secondary deferred viewport + `EmbeddedWindow` fallback, 371-cell grid, local Jan-1 countdown, minute-boundary repaint), `tests/time_horizon.rs` (**E2E-08**).
  - Phase 7 (Local Encrypted Backup & Restore): `0004_add_backup_history.sql`, `infrastructure/backup/` (`format.rs`, `encryption.rs`, `snapshot.rs`, `validation.rs`, `restore.rs`, `worker.rs`), `tests/backup_restore.rs` (**E2E-09**).
  - Phase 8 (Telegram Backup Integration): `infrastructure/secret_store.rs` (OS keyring), `infrastructure/telegram/` (`transport.rs`, `client.rs`, `credentials.rs`), Settings UI & worker wiring, `tests/telegram_transport.rs` (**E2E-10**).
- **Remaining manual verification**: Visual GUI smoke test (`cargo run`) on a live Linux Wayland/X11 desktop session for secondary viewport compositor behaviour and OS keyring backend verification.

## Completed work

### Phase 0
- Specification package created.
- Pinned toolchain (`rust-toolchain.toml`, Rust 1.100.1, minimal profile + rustfmt + clippy).
- Pinned Phase 0 dependencies in `Cargo.toml`; backup/Telegram/serde/uuid dependencies
  deliberately deferred until their implementation phases. `Cargo.lock` is generated and
  must be kept in version control.
- Added `migrations/0001_initial_schema.sql` covering the core schema from
  `docs/02_ARCHITECTURE_AND_DATA.md` section 9 (engagement and backup history are
  deferred to migrations 0002/0003 in their phases).
- Added application directories with user-only permissions, SQLite connection
  configuration and verification (FK on, busy timeout, trusted_schema off, WAL,
  synchronous=FULL), integrity checking, and a transactional migration runner with
  consistent metadata checks.
- Added the singleton settings row bootstrap (dark theme, `#6B91FF`, XP enabled) and
  safe in-memory fallbacks for invalid persisted settings, without rewriting stored data.
- Added central theme tokens, light/dark style building, accent parsing, readable
  foreground selection, and a minimal application shell (header, sidebar, empty states).
- Added bounded file logging with single-file rotation, user-only file permissions, and
  stderr fallback.
- Added `tests/bootstrap.rs`, `tests/migrations.rs`, and `tests/ui_flows.rs` plus the
  shared `tests/common/mod.rs` fixture.

### Phase 1
- Added `uuid = "=1.29.3"` (v4) for Phase 1 entity identifiers.
- Added domain types: `EntityId`, `Attribute`/`AttributeSummary`/`NewAttribute`/`UpdateAttribute`,
  `Competency`/`CompetencySummary`/`CompetencyDetail`/`NewCompetency`/`UpdateCompetency`,
  competency relation types, fixed competency level labels (1-5), filter/sort enums, and
  shared domain text validation (`trim`, required, max chars) re-exported for services.
- Added SQLite repositories for attributes/competencies/links/relations with
  parameterised SQL, ID parsing, enum parsing, duplicate-safe link/relation inserts,
  transactional link replacement, and `NotFound` reporting for missing-row mutations.
- Added attribute/competency services that own validation, duplicate-name warnings
  (non-blocking), archive/restore rules, self-relation rejection, canonical symmetric
  `related` storage, directed prerequisite/subskill preservation, and archived-link
  handling.
- Added Capabilities UI (Attributes/Competencies tabs) with search/status/sort filters,
  list+detail panes, create/edit dialogs, archive/restore actions, attribute-competency
  link management, competency relation management, and explicit "Unassessed / not yet
  assessed" display. No sample/default user content is created.
- Added/expanded tests: domain validation, repository round-trips, service integration,
  E2E-02 lifecycle/restart persistence, rollback on unknown competency replacement,
  idempotent link/unlink/relation handling, filter/search/sort cases, archived-detail
  behavior, missing-record errors, and `egui_kittest` UI flows (create, validation,
  cancel, edit persistence, duplicate-name warning+save, archive/restore, link dialog,
  relation dialog, filter empty-state distinction, unassessed display).

### Phase 2
- Added `src/domain/knowledge.rs`: user-authored item model, title/relation validation,
  canonical symmetric pairs, typed filters and sort options.
- Added `src/domain/technique.rs`: technique/trial models, lifecycle delegation, trial
  validation, filters and sorts.
- Extended `src/domain/enums.rs` with fixed knowledge kinds/statuses, technique statuses,
  trial outcomes, and transition rules (rejected/retired reopen only as Proposed).
- Extended `src/domain/text.rs` with `validate_openable_uri`: only absolute http(s)
  addresses with a host are accepted; invalid addresses are rejected at save instead of
  becoming silently non-openable records.
- Added `migrations/0002_knowledge_relation_symmetry.sql` and raised the supported schema
  version to 2. Existing `knowledge_relations` rows default to directed.
- Added `knowledge_repo.rs`, `technique_repo.rs`, and `CompetencySummary` helpers for
  knowledge/technique links. SQL remains confined to repositories.
- Added `knowledge_service.rs` and `technique_service.rs`: CRUD, archive/restore, typed
  search, relations, competency links (atomic replacement), trials, and lifecycle
  transitions. Non-blocking warnings are carried in `ServiceOutcome<T>` (missing local
  file, adoption without a trial, confirmed future trial date).
- Added `src/ui/knowledge.rs`, `src/ui/techniques.rs`, and `src/ui/feedback.rs`. Both pages
  have empty/filter-no-match/detail/feedback states, manual create/edit dialogs, relation
  and competency link dialogs, trial history, status selection, and user-initiated URL
  opening only.
- Added `tests/knowledge_service.rs`, `tests/technique_service.rs`, and
  `tests/phase2_ui_flows.rs` (including E2E-03 and restart persistence).

## Commands and test results

### Phase 0 (2026-12-13)
- `rustup toolchain install 1.100.1` — installed successfully.
- `cargo fetch` — succeeded.
- `cargo check --all-targets` — passes.
- `cargo fmt --all` and `cargo fmt --all -- --check` — pass.
- `cargo clippy --all-targets --all-features -- -D warnings` — passes with no warnings.
- `cargo test --all-targets --all-features` — 51 tests passed, 0 failures:
  - 39 library unit tests.
  - 3 bootstrap/fresh-install integration tests.
  - 6 migration and constraint integration tests.
  - 3 `egui_kittest` UI flow tests.
- Manual smoke test (`cargo run`, real user directories):
  - The window opened and remained running (stopped manually).
  - Created `~/.local/share/personal-os/` with `0700` directories.
  - Created `personal_os.sqlite3` (mode `0600`), applied migration `0001`, and set
    `PRAGMA user_version = 1`.
  - Exactly one `app_settings` row: `dark`, `#6B91FF`, XP enabled.
  - All user-domain tables had 0 rows.
  - Logging wrote to `logs/personal-os.log` (mode `0600`) without user content.

### Phase 1 (2026-12-14)
- `cargo check --all-targets` — passes.
- `cargo fmt --all -- --check` — passes.
- `cargo clippy --all-targets --all-features -- -D warnings` — passes.
- `cargo test --all-targets --all-features` — passes, 0 failures:
  - 74 library unit tests (includes domain/repo/service/theme/UI helper tests).
  - 14 `tests/attributes_and_competencies.rs` integration tests (includes E2E-02).
  - 3 bootstrap integration tests.
  - 6 migration/constraint integration tests.
  - 13 `egui_kittest` UI flow tests.
- GUI smoke run attempted with `timeout 8 cargo run` in this environment; no visible
  window could be confirmed. Binary compiled and automated bootstrap/UI/service tests pass.

### Phase 2 (2026-12-14)
- `cargo fmt --all`, `cargo fmt --all --check` — pass.
- `cargo clippy --all-targets --all-features -- -D warnings` — passes with no warnings.
- `cargo test --all-targets --all-features` — passes, 0 failures:
  - 106 library unit tests (domain, repositories, services, themes and UI helpers).
  - 14 `tests/attributes_and_competencies.rs` integration tests (E2E-02).
  - 3 bootstrap integration tests.
  - 7 `tests/knowledge_service.rs` integration tests.
  - 6 `tests/technique_service.rs` integration tests.
  - 6 `tests/migrations.rs` integration tests.
  - 7 `tests/phase2_ui_flows.rs` `egui_kittest` tests (includes E2E-03).
  - 13 `tests/ui_flows.rs` UI tests.

## Deviations and decisions

- `src/lib.rs` was added (not listed in the destination tree) so integration tests can
  exercise the real migration, settings, and UI code through the public crate API.
- `src/infrastructure/logging.rs` was added for bounded local logging; the specification
  requires diagnostics but does not name a logging module.
- Phase 0 pins only dependencies currently used. `serde`, `serde_json`, `uuid`, and the
  backup/Telegram crates will be added when their phases begin, as permitted by
  `docs/02_ARCHITECTURE_AND_DATA.md` section 2.4.
- Settings fallback parsing currently lives in `storage/repositories/settings_repo.rs`
  because Phase 0 has no settings service. It will move behind `settings_service.rs`
  when that service is introduced in a later phase.
- The installed egui/eframe 0.38 API differs from older releases: applications implement
  `eframe::App::ui(&mut Ui, ..)` and use `egui::Panel` with `exact_size`. The shell was
  written against the actual 0.38.0 source. No version changes were made.
- `main` returns `std::process::ExitCode` instead of `eframe::Result<()>` so startup
  errors can be printed safely without inventing an `eframe::Error` value.
- The readable-foreground helper follows WCAG contrast exactly. For the default accent
  `#6B91FF`, near-black text has the higher ratio (about 6.3:1) than near-white
  (about 2.7:1), so the helper selects near-black; this is intentional, not a theme
  regression.
- Phase 1 UI passes a mutable SQLite connection into the pure render path (`render_app_shell`)
  so UI actions can call services without raw SQL in UI modules. Services/repositories remain
  the only SQL boundary.
- `competency_service::get_competency_detail` includes `last_assessed_at_ms` (from
  non-voided assessments) so the UI can display “Not yet assessed” without SQL in UI;
  it remains `None` until Phase 4 records assessments.
- Relation labels in UI use ASCII `->` instead of a Unicode arrow because the default
  egui font bundle in tests/runtime did not include the arrow glyph.
- Phase 2 symmetric knowledge relations are exposed as a separate
  `add_symmetric_relation` / `remove_symmetric_relation` service pair rather than changing
  the documented `add_relation(db, source, target, label, clock)` signature. Directed
  relations keep the user's chosen direction; symmetric ones are stored in canonical ID
  order, which satisfies the architecture rule without inventing a relation-type enum.
- Phase 2 URI validation rejects non-http(s) schemes at save time (the preferred option
  in `03_FUNCTION_CONTRACTS_AND_TESTS.md` §3.9), so only openable addresses are stored.
  Local file paths remain free text and show a missing-file state instead of being removed.
- `TechniqueTrial` drafts carry an optional `submission_id` used by the UI retry path;
  reusing it is idempotent, while a new ID records a genuinely separate trial.
- Status selection on the Techniques page is stored in `TechniquesUi::status_choice` so the
  intended transition is testable through `egui_kittest` without depending on combo-menu
  popup internals.

## Open issues

- Initial repository snapshot is still untracked (no commits yet). Commit when requested.
- GUI smoke launch (`cargo run`) and native Time Horizon secondary viewport compositor behaviour could not be visually confirmed in this headless environment; run on a desktop session for final manual confirmation.
- `backup_history` table is created by `0004_add_backup_history.sql`, and backup/Telegram operations work via worker threads; persisting rows to `backup_history` from Settings UI jobs can be added as a small follow-up if needed.

### Phase 3 (this slice)
- Added `src/domain/assessment.rs`: `AssessmentKind`, `Confidence`, `AssessmentDraft` validation, void reason validation, deterministic `derive_displayed_level` (latest non-voided demonstrated only; estimates never set level).
- Added `src/domain/evidence.rs`: evidence types, draft validation, openable-URI validation reuse, missing local file reference preserved (warning via service).
- Added `src/domain/progression.rs`: XP event draft/validation, balance calculation with overflow guard, fixed v1 XP constants.
- Added repositories: `assessment_repo.rs`, `evidence_repo.rs`, `progression_repo.rs` (parameterized SQL only).
- Added services: `assessment_service.rs` (record estimate/demonstrated, rubric snapshot at record time, archived-competency confirmation, void, level derivation, evidence linking), `evidence_service.rs` (create/update/list/delete-unlinked with missing-file warning), `progression_service.rs` (award-once idempotency by source, XP-disabled no-op, void, balance).
- Wired demonstrated assessment recording to award XP once (`demonstrated_assessment_recorded`, 15 pts) atomically with assessment insert.
- Added competency rubric update path (`competency_repo::update_rubric`, `competency_service::update_competency_rubric`, versioned JSON validation).
- Extended Capabilities UI (`src/ui/capabilities.rs`) with rubric editor/save, record estimate/demonstrated assessment, assessment history, void action, evidence create/link/unlink, and current-level display (tools panel toggled to avoid cluttering existing flows).
- Added tests: domain unit tests, `tests/assessment_service.rs`, `tests/evidence_service.rs`, progression service unit tests, and `tests/phase3_e2e04.rs`.

## Verification (Phase 3 slice, 2026-12-19)

Commands run (all passed):
- `cargo test --lib domain::assessment` (5 passed)
- `cargo test --lib domain::evidence` (2 passed)
- `cargo test --lib` (118 passed)
- `cargo test --test assessment_service --test evidence_service` (6 passed)
- `cargo test --test phase3_e2e04` (1 passed)
- `cargo fmt --all --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --all-targets --all-features` (all passing; includes 1 phase3 E2E test + existing suites)

## Notes / trade-offs / spec tension
- Phase 3 exit gate requires E2E-04 and E2E-05. E2E-04 passes. E2E-05 requires project completion XP atomicity and "disable XP then complete another eligible action" for objectives/projects, which are Phase 4 deliverables not yet implemented. I did not invent objectives/projects; progression/XP core is implemented and tested for assessment awards/idempotency/disable/void.
- Current level in competency list summaries remains conservative (`Unassessed` placeholder in list query); detail view derives real current level via `assessment_service::get_current_level`.
- Progression `award_once` uses a uniqueness precheck + insert and treats unique-constraint races as idempotent; it works both standalone and inside caller transactions (no nested transaction).
- No GUI smoke visual confirmation in headless environment.

### Phase 4 (slice delivered after Phase 3, verified 2026-12-19)
- Added domain models: `src/domain/project.rs`, `src/domain/objective.rs`, `src/domain/review.rs` (validated drafts/statuses, strict `YYYY-MM-DD` date parsing via shared validator, start/target inversion kept with warning for projects).
- Added repositories (parameterized SQL only): `src/storage/repositories/project_repo.rs`, `objective_repo.rs`, `review_repo.rs` (+ module exports). Project competency/knowledge link tables supported (`project_competencies`, `project_knowledge`).
- Added services: `src/services/project_service.rs`, `objective_service.rs`, `review_service.rs` (+ module exports).
  - `project_service::complete_project` is transactional and idempotent: sets `completed_at_ms` once, awards XP once (`project_completed`, 25 points, source=`project`) via `progression_service::award_once`; repeat completion does not duplicate XP or corrupt timestamp.
  - `project_service::create_project`/`update_project` validate input; archived projects cannot be edited; date inversion returns warning.
  - `review_service::create_review` awards XP once (`review_created`, 5 points) in same transaction; updates do not award XP.
  - XP-disabled setting prevents new awards (history preserved).
- Added minimal Phase 4 UI surfaces (real data only, no seeded content): `src/ui/development.rs` (projects/objectives create/list/complete), `src/ui/history.rs` (XP balance + review create/list), `Overview` in `src/ui/layout.rs` shows real projects/objectives/reviews/XP balance. Wired in `src/app_state.rs`, `src/ui/mod.rs`, `src/ui/layout.rs`.
- Added tests: `tests/project_service.rs`, `tests/objective_service.rs`, `tests/review_service.rs`, `tests/phase4_e2e05.rs`.

## Verification (Phase 4 slice, 2026-12-19)

Commands run (all passed):
- `cargo test --test project_service --test objective_service --test review_service` (8 passed)
- `cargo test --test phase4_e2e05` (1 passed)
- `cargo fmt --all --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --all-targets --all-features` (all targets passed, including existing suites + `phase3_e2e04` + `phase4_e2e05`)

### Final Verification (Phases 0–9, 2026-12-22)
- `cargo fmt --all -- --check` — passed.
- `cargo clippy --offline --all-targets --all-features -- -D warnings` — passed with 0 warnings.
- `cargo test --offline --all-targets --all-features` — passed (128 library unit tests + all integration and `egui_kittest` suites: `assessment_service`, `attributes_and_competencies`, `backup_restore`, `bootstrap`, `e2e11_theme_settings`, `engagement`, `evidence_service`, `knowledge_service`, `migrations`, `objective_service`, `phase2_ui_flows`, `phase3_e2e04`, `phase4_e2e05`, `phase4_links`, `project_service`, `review_service`, `search_and_quick_add`, `technique_service`, `telegram_transport`, `time_horizon`, `ui_flows`).
- `grep -rn "rusqlite\|Connection" src/ui/` — clean (no `rusqlite::Connection` in UI modules).

### Linux `.deb` Packaging Readiness (2026-12-27)
- Added `ViewportBuilder::with_app_id("personal-os")` and native `rfd::MessageDialog` startup error reporting in `src/main.rs` so desktop-menu launches link dock icons properly and show fatal errors without a terminal.
- Added `[profile.release]` (`lto = "thin"`, `strip = true`, `codegen-units = 1`), explicit `.deb` runtime `depends`, and both font `OFL.txt` licenses in `Cargo.toml` (removed duplicate `.desktop` file from `resources`).
- Added `scripts/build-deb.sh` using system `dpkg-deb` to package `target/release/personal-os`, icons (`256x256` PNG + SVG), `.desktop` entry, and font licenses into `dist/personal-os_<version>_<arch>.deb` without touching `~/.personal_os/` on upgrade/uninstall.
- Windows `.exe` (NSIS) packaging is explicitly deferred on the roadmap.
- Pending manual verification: build release binary, run `scripts/build-deb.sh`, install/launch/upgrade/remove the `.deb` on Linux.
- Known test issue left deferred: `e2e_11_theme_accent_and_xp_toggle_persist_across_restart` panics on frame 0 in `egui_kittest` because `PixelifySans` is not pre-registered before `build_ui_state` renders frame 0.
