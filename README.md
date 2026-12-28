# Personal OS

A private, local-first desktop app for tracking what you can actually do—not just what you've checked off.

Personal OS gives you a quiet, structured workspace to map out broad **strength areas**, specific **skills**, supporting **knowledge**, practice **methods**, **projects**, **objectives**, **reviews**, and **evidence-backed assessments**. Everything lives in a single SQLite database on your machine under `~/.personal_os/`. There are no user accounts, no cloud database, no subscription, and no pre-filled sample library telling you what to learn.

> **Status:** Early release (`0.1.0`, local development). Core desktop features run from source on Linux, and the local Debian `.deb` package builds and installs via `apt`. Signed APT repository hosting is scripted for publishing updates. Windows `.exe`, AppImage, and Flatpak distribution are deferred.

<!-- SCREENSHOT: home-overview-light.png
Capture: Open the Home screen in Light theme with sample personal records populated.
Show: The accent-coloured header bar, full left sidebar with pixel icons and labels, 4 coloured count tiles, and recently updated skills with 5 level boxes and Open buttons.
-->

![Personal OS Home screen in light theme](docs/assets/screenshots/home-overview-light.png)

## Why Personal OS Exists

Most productivity tools track *activity*: tasks completed, streaks kept, hours logged, courses finished. That tells you how busy you were, not whether you actually got better at something.

Personal OS separates **effort** from **demonstrated ability**:

- Your **skill level (1–5)** comes strictly from your most recent valid *demonstrated assessment*—never from an initial guess, time spent, or XP.
- **XP** is an optional participation ledger you can hide completely in Settings.
- **Your database starts empty.** You decide every strength area, skill, rubric, subject, method, project, and review.
- **Your data stays yours.** Local SQLite storage, plus optional encrypted `.posbackup` snapshots (Argon2id + XChaCha20-Poly1305) before anything ever leaves your computer.

## Who It's For

- Self-directed learners, engineers, makers, and generalists tracking long-term capability development across multiple fields.
- People who want structured, evidence-backed self-assessment without cloud lock-in, social feeds, or AI coaching.
- Anyone who likes crisp, tactile, neo-brutalist desktop tools that get out of the way.

*(Personal OS intentionally does not replace your daily to-do list or calendar—keep using whatever daily planning system already works for you.)*

## Key Features

- **Home & Global Search** — Real record counts in four high-contrast tiles, recently updated skills with five-box level meters, Quick Add (`Ctrl+N`), and global search (`Ctrl+K`).
- **Strength Areas & Skills** — Many-to-many grouping of broad capabilities and specific skills, with prerequisite/subskill/related links, optional structured rubrics ("What good looks like"), assessments, proof, and append-only history.
- **Interactive Skill Map** — A 4-column visual neighbourhood (`Strength areas → Skills → Linked to this skill → Proof`) with pan/zoom, a focus skill picker, Direct links vs Wider view, archive toggle, and a keyboard-friendly text list mode.
- **Knowledge Library** — User-authored disciplines, concepts, models, resources, and notes with typed relations and multi-skill linking.
- **Methods & Trials** — Track techniques through `Proposed → Testing → Adopted` (or `Rejected`/`Retired`) with dated trial logs.
- **Projects, Objectives & Reviews** — Outcome-oriented work linked directly to skills and knowledge, plus chronological reviews and an optional XP event ledger in History.
- **IN-CUP Engagement Sessions** — Focused timer and reflection workflow built around Interest, Novelty, Challenge, Urgency, and Passion.
- **Time Horizon Window** — A separate native desktop window displaying the calendar year as a responsive square-cell grid (switching to portrait `7×53` on tall windows) and a live countdown to January 1.
- **Encrypted Backups & Optional Telegram Delivery** — Local Argon2id + XChaCha20-Poly1305 `.posbackup` archives verified before writing, plus optional Telegram Bot upload/download using your OS keyring for the bot token.
- **Neo-Brutalist Retro OS Theme** — Square corners, 3 px outlines, 4 px hard offset shadows, bundled *Pixelify Sans* and *Atkinson Hyperlegible* fonts, 12×12 pixel icons, independent Light and Dark palettes, and a configurable accent colour.

<!-- SCREENSHOT: map-skill-neighborhood.png
Capture: Open the Map screen focused on a skill connected to a strength area, knowledge item, method, project, assessment, and proof (Wider mode).
Show: The Focus dropdown, filter checkboxes, all 4 columns with connecting lines, and node subtitles showing levels/statuses.
-->

![Personal OS interactive Map view](docs/assets/screenshots/map-skill-neighborhood.png)

## A Look at the Interface

Personal OS uses a restrained neo-brutalist, retro-OS aesthetic: warm paper tones in Light mode (`#f4efe2`), deep slate in Dark mode (`#1d1e26`), crisp black/cream outlines, zero corner rounding, and pixel icons drawn directly with `egui::Painter`. Narrow windows collapse the sidebar to icons (down to `480×360`), so it stays usable inside tiling window managers like COSMIC.

<!-- SCREENSHOT: home-overview-dark.png
Capture: Switch to Dark theme in Settings and open the Home screen with the same populated records.
Show: Dark slate canvas, cream outlines, bright count tiles with dark text, and automatic contrast on the accent header.
-->

![Personal OS Home screen in dark theme](docs/assets/screenshots/home-overview-dark.png)

## Quick Start (Build from Source)

### Prerequisites

- **Rust** `1.100.1` (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)) with `cargo`
- **Linux system libraries** for `eframe` / `glow` / `rfd` (X11, Wayland, OpenGL, `xkbcommon`, `xdg-desktop-portal`)

### Run locally

```bash
git clone https://github.com/OkeAyomidePeter/PersonalOs.git
cd PersonalOs
cargo run
```

On first launch, Personal OS creates `~/.personal_os/` for your SQLite database, backups, attached file directory, and rotated logs, then opens the 9-step onboarding guide. You can skip onboarding or revisit it anytime from **Help** or **Settings**.

### Release build

```bash
cargo build --release --offline
```

For Debian (`.deb`) packaging status, prerequisites, and verification steps, see [`docs/BUILDING_AND_DISTRIBUTION.md`](docs/BUILDING_AND_DISTRIBUTION.md).

## Current Limitations

- **Single-user, local-only** — No cloud sync, mobile app, or multi-user collaboration.
- **No preloaded templates** — First launch is intentionally empty; you author all structure yourself.
- **Local `.deb` verified; APT hosting pending** — Building and installing `personal-os_0.1.0_amd64.deb` via `sudo apt install` is verified on Linux. Hosting a public signed APT repository for automatic `apt upgrade` updates is scripted in `scripts/build-apt-repo.sh` and ready to publish. Windows `.exe` (NSIS), AppImage, and Flatpak are deferred.
- **No live DB reopen after restore** — Restoring a backup replaces the database file on disk; restart the app to ensure the live connection sees the restored database cleanly.
- **Known UI test issue** — `e2e_11_theme_accent_and_xp_toggle_persist_across_restart` currently panics on frame 0 in `egui_kittest` because the custom `PixelifySans` font family is not pre-registered before `build_ui_state` executes its first pass.

## Documentation

| Document | What it covers |
| --- | --- |
| [`docs/PRODUCT_AND_DESIGN.md`](docs/PRODUCT_AND_DESIGN.md) | Product philosophy, every screen and workflow, label dictionary, neo-brutalist design system, responsive layout, and accessibility |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Layered architecture, module map, data flows, SQLite schema (all 26 tables), invariants, backup crypto, Telegram integration, and testing |
| [`docs/BUILDING_AND_DISTRIBUTION.md`](docs/BUILDING_AND_DISTRIBUTION.md) | Build prerequisites, dev/release builds, runtime directories, Debian `.deb` packaging plan, and troubleshooting |
| [`docs/IMPLEMENTATION_NOTES.md`](docs/IMPLEMENTATION_NOTES.md) | Chronological engineering log and verification notes |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Local setup, code rules, testing expectations, design guidelines, and PR checklist |
| [`SCREENSHOTS.md`](SCREENSHOTS.md) | Complete checklist of screenshots to capture and where each image goes |

## Contributing

Contributions are welcome once you've read [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`AGENTS.md`](AGENTS.md). The project keeps strict architectural boundaries (no SQL in UI, `#![forbid(unsafe_code)]`, parameterised queries only, no unapproved sample seed data) so the codebase stays small, safe, and easy to reason about.

## License

Personal OS is licensed under the [MIT License](LICENSE).

Bundled fonts under `assets/fonts/` ship with their own SIL Open Font License (`OFL.txt`) files:

- **Atkinson Hyperlegible** — `assets/fonts/Atkinson_Hyperlegible/OFL.txt`
- **Pixelify Sans** — `assets/fonts/Atkinson_Hyperlegible,Pixelify_Sans/Pixelify_Sans/OFL.txt`
