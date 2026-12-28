# Contributing to Personal OS

Thanks for your interest in contributing to Personal OS. This guide covers how the repository is set up, the rules that keep it small and safe, and how to submit changes cleanly.

Where a rule comes directly from the repository configuration or [`AGENTS.md`](AGENTS.md), it is marked as a **project requirement**. Helpful habits that are not yet enforced by tooling are labelled as **conventions**.

---

## Prerequisites

- **Rust toolchain:** `1.100.1`, minimal profile with `rustfmt` and `clippy` (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)).
- **Linux development packages** (for `eframe`, `glow`, `wayland`/`x11`, and `rfd`): C compiler, `pkg-config`, and development headers for X11, XCB, `xkbcommon`, Wayland, and OpenGL.
- **SQLite:** No system SQLite needed—`rusqlite` uses the `bundled` feature.
- **`dpkg-deb`** (optional): Only needed if you plan to run `scripts/build-deb.sh`.

## Local Setup

```bash
git clone https://github.com/OkeAyomidePeter/PersonalOs.git
cd PersonalOs
cargo run
```

- On launch, Personal OS writes local state to `~/.personal_os/` (`personal_os.sqlite3`, `backups/`, `files/`, `logs/`).
- **Never commit** your local database, `*.posbackup` files, logs, `.env` files, tokens, or `dist/` build artifacts. These are ignored in [`.gitignore`](.gitignore).
- If you want to test against a clean database without touching your own records, back up `~/.personal_os/` first or run automated tests (which always use temporary directories via `tempfile`).

## Repository Structure

```text
PersonalOs/
├── assets/
│   ├── desktop/personal-os.desktop   # Linux desktop entry template
│   ├── fonts/                        # Bundled Atkinson Hyperlegible + Pixelify Sans & OFL.txt
│   └── icons/                        # App icon (png, ico, svg)
├── docs/                             # Product, architecture, packaging, and engineering notes
├── migrations/                       # Forward-only SQLite migrations (0001..0005)
├── scripts/build-deb.sh              # Local dpkg-deb packaging helper
├── src/
│   ├── main.rs                       # Binary entry point, DB bootstrap, viewport setup
│   ├── lib.rs                        # Crate root (#![forbid(unsafe_code)])
│   ├── app.rs                        # eframe::App shell & background backup worker wiring
│   ├── app_state.rs                  # Top-level UI state structs
│   ├── errors.rs                     # Typed errors & user-facing message mapping
│   ├── domain/                       # Pure entities, validation, enums (no egui/rusqlite)
│   ├── infrastructure/               # Clock, logging, OS keyring, backup crypto, Telegram
│   ├── services/                     # Use cases, transactions, ServiceContext wrapper
│   ├── storage/                      # Connection PRAGMAs, migrations, paths, repositories
│   └── ui/                           # egui screens, reusable components, theme, pixel icons
└── tests/                            # 23 integration & egui_kittest test files + common/
```

## Development & Verification Commands

Run these before opening a pull request (**project requirements** from [`AGENTS.md`](AGENTS.md)):

```bash
cargo fmt --all -- --check
cargo clippy --offline --all-targets --all-features -- -D warnings
cargo test --offline --all-targets --all-features
```

To run a single test file while iterating:

```bash
cargo test --offline --test assessment_service
```

To build a release binary:

```bash
cargo build --release --offline
```

> **Known test caveat:** At the time of writing, `tests/e2e11_theme_settings.rs` (`e2e_11_theme_accent_and_xp_toggle_persist_across_restart`) panics on frame 0 in `egui_kittest` because the custom `PixelifySans` font family is not pre-registered before `HarnessBuilder::build_ui_state` runs its initial pass. Do not silence or delete the test without fixing the root cause cleanly.

## Architecture & Code Rules

The following are **project requirements** (see [`AGENTS.md`](AGENTS.md) and [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)):

- **Rust only** for application logic, with `#![forbid(unsafe_code)]` at the crate root.
- **Exact pinned dependencies** in [`Cargo.toml`](Cargo.toml) (`eframe = "=0.38.0"`, `egui = "=0.38.0"`, `rusqlite = "=0.43.0"`). Commit `Cargo.lock`. Do not silently upgrade dependencies or add new crates without discussion.
- **Layer boundaries:**
  - `src/domain/` must stay independent of `egui` and `rusqlite`.
  - `src/ui/` must **never** import `rusqlite` directly; call service functions through `ServiceContext`.
  - Business rules belong in `src/domain/` and `src/services/`, not in repositories or UI rendering code.
- **SQL safety:** Parameterised queries only. Never format user content into SQL strings. Use transactions for multi-row state changes.
- **Error handling:** No `unwrap()` or `expect()` in production paths (acceptable in tests and justified compile-time constants). Return typed errors from `src/errors.rs` and convert them into actionable user messages.
- **Secrets & privacy:** Never store Telegram bot tokens or backup passphrases in SQLite, logs, source code, or settings files. Never upload an unencrypted database snapshot.
- **Data invariants:**
  - Do not add sample/seed user content to the database.
  - Never derive a competency level from XP, practice counts, or initial estimates.
  - Never silently overwrite a database during restore.
  - Never add a server, user accounts, cloud DB, live sync, or external AI calls.

## Testing Expectations

- Pure domain calculations and boundary cases need deterministic unit tests.
- Service use cases that touch persistence need integration tests against a temporary SQLite database (`tests/common/mod.rs`).
- Major UI workflows should have `egui_kittest` interaction tests where supported.
- Network tests must use a fake transport (never require a real Telegram account or network access).
- Backup/restore tests must use temporary files and cover wrong-passphrase and corruption cases.

## UI & Design Contribution Guidelines

Personal OS follows a **neo-brutalist + retro OS** aesthetic (documented in detail in [`docs/PRODUCT_AND_DESIGN.md`](docs/PRODUCT_AND_DESIGN.md)):

- **Use `ThemeTokens` in [`src/ui/theme.rs`](src/ui/theme.rs).** Do not hard-code hex/RGB colours in screen modules.
- **Reuse shared components** in `src/ui/components/` (`form_dialog`, `form_field`, `date_field`, `choice_field`, `primary_button`, `secondary_button`, `section_panel`, `colored_metric_tile`, `badge`, `empty_state_panel`, `teaching_empty_state`).
- **Keep the shape language consistent:** square corners (`CornerRadius::ZERO`), 3 px outlines (`OUTLINE_WIDTH`), 4 px hard offset shadows (`egui::Shadow { offset: [4, 4], blur: 0, spread: 0, .. }`), and press-shift feedback on buttons.
- **Respect fonts & icons:** *Pixelify Sans* for headings only; *Atkinson Hyperlegible* for body text, controls, and numbers. Use 12×12 pixel icons in [`src/ui/icons.rs`](src/ui/icons.rs) rather than emoji or mixed icon sets.
- **Support narrow windows:** Test changes mentally and manually at `1366×768`, `683×768`, `683×384`, and `480×360`. Wrap toolbars with `horizontal_wrapped`, clamp modal widths, and ensure Save/Cancel remain reachable inside scrolling dialogs.
- **Plain labels:** Put user-facing domain terms in [`src/ui/labels.rs`](src/ui/labels.rs) rather than scattering strings across screens.
- **Keep UI copy direct:** Explain how to use a control or prevent a mistake; avoid defensive meta-commentary about what the app does not do.

## Reporting Bugs

No GitHub issue templates exist yet. When reporting a bug, include (**convention**):

1. Personal OS version / commit hash.
2. OS and desktop environment / compositor (e.g., Pop!_OS COSMIC Wayland, Ubuntu GNOME X11).
3. Window size if the issue is visual or layout-related.
4. Steps to reproduce, what you expected, and what actually happened.
5. Relevant redacted lines from `~/.personal_os/logs/personal-os.log` (never attach your database, backup passphrase, or Telegram token).

## Proposing Features

Before writing code for a new feature, open an issue or short proposal describing:

- The concrete problem it solves for a single-user, local-first workflow.
- Whether it requires a schema migration or new dependency.
- How it fits existing domain invariants (no XP-as-level, no seed content, no cloud/account requirement).

## Pull Request Expectations

There is no PR template or automated CI workflow yet. Before submitting a PR (**convention**):

- Keep changes focused on one logical slice (avoid bundling unrelated refactors with feature work).
- Run `cargo fmt`, `cargo clippy`, and `cargo test` commands listed above and note any failures honestly.
- Update documentation under `docs/` if you change architecture, schema, user workflows, or packaging.
- Update [`docs/IMPLEMENTATION_NOTES.md`](docs/IMPLEMENTATION_NOTES.md) for meaningful engineering changes.
- For UI changes, describe which window sizes and themes (Light + Dark) you checked manually.
