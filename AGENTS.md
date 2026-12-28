# Coding Agent Instructions

You are implementing **Personal OS**, a private single-user local desktop application. Treat this document and the three files under `docs/` as the complete product and engineering specification. Do not rely on prior chat context or invent new product requirements.

## 1. Required reading

Before writing code, read all of:

- `docs/01_PRODUCT_AND_UX.md`
- `docs/02_ARCHITECTURE_AND_DATA.md`
- `docs/03_FUNCTION_CONTRACTS_AND_TESTS.md`

If two requirements appear to conflict, use this priority order:

1. Explicit non-negotiable decisions in this file.
2. Product behaviour in `01_PRODUCT_AND_UX.md`.
3. Data and architecture invariants in `02_ARCHITECTURE_AND_DATA.md`.
4. Function and testing contracts in `03_FUNCTION_CONTRACTS_AND_TESTS.md`.

Do not quietly resolve a genuine contradiction by inventing a feature. Record it in `docs/IMPLEMENTATION_NOTES.md` and choose the simpler, less destructive interpretation.

## 2. Product identity and scope

Build a clean, understated, slightly futuristic personal development instrument. It is not a SaaS product, task manager, social network, AI coach, or generic habit tracker.

It manages user-created:

- Attributes and competencies.
- Knowledge items (disciplines, concepts, models, resources, notes).
- Techniques and trials.
- Assessments and evidence.
- Objectives and projects.
- IN-CUP engagement sessions.
- XP events, reviews, settings, and encrypted backups.

Time Horizon is a separate native window. The existing external daily planning process remains external; do not reproduce it.

## 3. Hard constraints

- Rust only for application logic.
- Use `egui` through `eframe`, with the exact versions in `02_ARCHITECTURE_AND_DATA.md`.
- Use SQLite through `rusqlite`, with ordinary bundled SQLite. Do not add SQLCipher.
- Use migrations from the beginning.
- Use UUID identifiers and UTC Unix-millisecond timestamps.
- Keep domain rules independent of egui and SQLite.
- Keep SQL out of UI code.
- Keep business rules out of repositories and UI rendering functions.
- Do not use `unsafe` in application code. Put `#![forbid(unsafe_code)]` at the crate root.
- Do not add a server, user account, cloud database, live synchronisation, or multi-user support.
- Do not add a generic plugin system, generic EAV data store, or generic entity framework.
- Do not create any sample or recommended user content in the database.
- Do not call external AI services or access the network except for the explicit Telegram backup integration.
- Never put a Telegram bot token or backup passphrase in SQLite, logs, source code, or ordinary settings files.
- Never upload an unencrypted database snapshot.
- Never silently overwrite a database during restore.
- Never treat XP as a competency score.
- Never label an elapsed day as a failed or unproductive day.

## 4. Implementation approach

Work in small vertical slices. For every slice:

1. Write or update the relevant test first.
2. Implement the smallest behaviour that makes the test pass.
3. Run the focused test.
4. Run formatting and relevant static checks.
5. Refactor without changing behaviour.
6. Run the full test suite before marking the slice complete.

Do not generate the entire application in one giant pass. Do not create empty modules that are not needed yet. The planned file tree is a destination structure; introduce files when the corresponding slice begins.

### Tests required for new code

- Every public domain/service/repository function must have at least one direct unit or integration test.
- Every pure calculation must have deterministic unit tests, including boundary cases.
- Every service use case that touches persistence must have an integration test against a temporary SQLite database.
- Every major UI workflow must have an `egui_kittest` interaction test where the control tree permits it.
- Critical end-to-end flows must test the full service path: UI intent → service → repository → SQLite → returned state.
- Do not claim an end-to-end test exists when only a unit test exists.
- Network tests must use a fake transport or local mock server. Never require a real Telegram account or network connection in CI.
- Backup/restore tests must use temporary files, a known passphrase, and corrupted/wrong-password cases.

A test per trivial getter is unnecessary if the getter has no behaviour, but no meaningful public function may be introduced without a test. Do not write one enormous test that merely asserts the app launches and call the feature tested.

## 5. Data entry and first-run rules

A fresh installation must open into a useful empty state. The app may create its own schema, settings defaults, local application directories, and migration metadata. It must not populate the user's knowledge or capability catalogue.

The user types every attribute, competency, discipline, concept, model, resource, technique, objective, project, rubric, and review. UI copy may explain what a field means, but must not create example records or pre-populate content.

Direct classification means:

- The user chooses the type in Quick Add.
- The corresponding form opens.
- The user can save with only required fields.
- Optional links can be added now or later.
- There is no catch-all discovery inbox.

## 6. Code quality

- Prefer explicit types and small functions.
- Keep functions single-purpose and return typed errors.
- Do not use `unwrap()` or `expect()` in production paths. They are acceptable in tests and in compile-time constants with an explicit reason.
- Validate input at service boundaries, not only in the UI.
- Use SQLite constraints as a second line of defence.
- Use transactions for multi-row state changes.
- Use parameterised SQL only. Never format user content into SQL strings.
- Do not swallow errors. Convert them into actionable user-facing messages and log technical context without secrets.
- Avoid unnecessary `Arc<Mutex<...>>`, async runtimes, global mutable state, or background services.
- Keep the app usable when the Telegram integration is unconfigured or unavailable.
- Keep the main UI responsive during backup and network operations; use a bounded worker thread and message channel for these operations.

## 7. Completion gates

A feature is not complete until:

- Its documented behaviour exists.
- Validation and edge cases are handled.
- Tests cover normal and failure paths.
- The UI has loading, empty, success, and error states where applicable.
- Keyboard focus and basic accessibility labels work.
- It persists correctly across app restart where persistence is expected.
- It does not create unwanted default content.
- `cargo fmt --check` passes.
- `cargo clippy --all-targets --all-features -- -D warnings` passes, except for a narrowly documented upstream lint that cannot reasonably be fixed.
- `cargo test --all-targets --all-features` passes.

## 8. Required build order

Follow the detailed build sequence in `03_FUNCTION_CONTRACTS_AND_TESTS.md`. In summary:

1. Project shell, paths, database, migrations, settings, theme.
2. Attributes and competencies.
3. Knowledge and techniques.
4. Assessments, evidence, and progression.
5. Objectives, projects, reviews, and XP.
6. IN-CUP engagement sessions.
7. Time Horizon secondary viewport.
8. Local encrypted backup and restore.
9. Telegram delivery/retrieval.
10. Hardening, packaging, and final acceptance.

Do not implement Telegram before local backup and restore are proven reliable.

## 9. Agent reporting

Maintain `docs/IMPLEMENTATION_NOTES.md` with:

- Current phase.
- Files added or changed.
- Commands/tests run and their results.
- Unresolved issues or trade-offs.
- Any deviation from this specification and why it was necessary.

Do not mark a phase complete based on code generation alone. It is complete only after its acceptance tests pass.

## 10. Repository hygiene

- Commit `Cargo.lock` and all migrations/specification changes.
- Ignore `/target/`, local SQLite databases and WAL/SHM files, `*.posbackup`, logs, secrets, and temporary files.
- Never commit the user's actual database, Telegram token, backup passphrase, or real backup file.
- Keep only test fixtures in the repository; production startup must never import test fixtures.
