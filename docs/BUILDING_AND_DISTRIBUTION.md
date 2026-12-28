# Building, Configuration & Distribution

This guide covers building **Personal OS** from source, runtime directories and configuration, the current **Debian (`.deb`)** packaging path, and troubleshooting.

---

## Status Summary

| Target / Artifact | Current Status |
| --- | --- |
| **Build from source (Linux)** | Supported (`cargo run`, `cargo build --release --offline`) |
| **Debian package (`.deb`)** | **Verified locally** (`cargo build --release --offline`, `./scripts/build-deb.sh`, and `sudo apt install ./dist/personal-os_0.1.0_amd64.deb` succeeded on `amd64`). |
| **Signed APT repository** | **Scripted** (`scripts/build-apt-repo.sh`); ready to sign with your GPG key and host on static HTTPS (e.g., GitHub Pages). |
| **Windows installer (`.exe` / NSIS)** | **Deferred** (on roadmap; metadata stub in `Cargo.toml`, not built or tested on Windows) |
| **AppImage** | **Deferred** (out of scope for current packaging work) |
| **Flatpak** | **Deferred** (out of scope for current packaging work) |

---

## 1. Prerequisites

- **Rust toolchain:** `1.100.1` (pinned in [`rust-toolchain.toml`](../rust-toolchain.toml)), minimal profile with `rustfmt` and `clippy`.
- **SQLite:** Bundled automatically via `rusqlite` (`features = ["bundled", "backup"]`)—no system `libsqlite3-dev` required.
- **Linux GUI build dependencies:** C compiler, `pkg-config`, and development headers for X11 (`libx11-dev`), XCB (`libxcb1-dev`), `xkbcommon` (`libxkbcommon-dev`), Wayland (`libwayland-dev`), OpenGL (`libgl1-mesa-dev`), and `xdg-desktop-portal` at runtime for `rfd` native file dialogs.
- **OS keyring backend** (optional, only for saving the Telegram bot token): Secret Service / GNOME Keyring / KWallet daemon.
- **`dpkg-deb`** (only for running `scripts/build-deb.sh` on Debian/Ubuntu-family Linux).

## 2. Build Commands

### Development build & run

```bash
cargo run
```

*(Note: `Cargo.toml` sets `opt-level = 1` for the crate and `opt-level = 2` for dependencies in dev builds so egui stays responsive.)*

### Verification checks

```bash
cargo fmt --all -- --check
cargo clippy --offline --all-targets --all-features -- -D warnings
cargo test --offline --all-targets --all-features
```

### Release build

```bash
cargo build --release --offline
```

Release profile settings in [`Cargo.toml`](../Cargo.toml):

```toml
[profile.release]
lto = "thin"
strip = true
codegen-units = 1
```

Binary output: `target/release/personal-os`.

---

## 3. Runtime Data & Configuration

There is no config file to edit by hand and no required environment variables.

### User Data Directory

Resolved in [`src/storage/paths.rs`](../src/storage/paths.rs):

| Path | Contents |
| --- | --- |
| `~/.personal_os/personal_os.sqlite3` | Primary SQLite database (plus `-wal` / `-shm` sidecars while running) |
| `~/.personal_os/backups/` | Encrypted `.posbackup` archives and safety snapshots before restore |
| `~/.personal_os/files/` | Directory reserved for local user files alongside evidence |
| `~/.personal_os/logs/personal-os.log` | Bounded file log (rotates at 2 MiB; keeps `personal-os.log.1`, mode `0o600` on Unix) |
| `~/.personal_os/cache/` | Cache directory |

*(If no home directory can be resolved, `directories::ProjectDirs::from("com", "PersonalOS", "personal-os")` is used as fallback.)*

### Environment Variables

| Variable | Effect |
| --- | --- |
| `RUST_LOG` | Optional log filter parsed by `tracing_subscriber::EnvFilter`. Defaults to `personal_os=info,warn`. |

No secrets are read from environment variables. Backup passphrases are entered per operation in the UI and never persisted; Telegram bot tokens live in the OS keyring (`com.PersonalOS.personal-os`).

---

## 4. Intended Debian (`.deb`) Packaging Process

> **Not yet verified for distribution.** The steps below describe the intended packaging workflow using [`scripts/build-deb.sh`](../scripts/build-deb.sh) (zero extra Rust tooling beyond `dpkg-deb`). Clean-install and uninstall checks must be completed on a target Debian/Ubuntu-family desktop before publishing a package.

### Step 1: Build the release binary

```bash
cargo build --release --offline
```

### Step 2: Assemble the `.deb` package

```bash
./scripts/build-deb.sh
```

What [`scripts/build-deb.sh`](../scripts/build-deb.sh) stages into `dist/personal-os_<version>_<arch>.deb`:

| Package Path | Source in Repo |
| --- | --- |
| `/usr/bin/personal-os` | `target/release/personal-os` (`0755`) |
| `/usr/share/applications/personal-os.desktop` | `assets/desktop/personal-os.desktop` (`0644`) |
| `/usr/share/icons/hicolor/256x256/apps/personal-os.png` | `assets/icons/personal-os.png` (`0644`) |
| `/usr/share/icons/hicolor/scalable/apps/personal-os.svg` | `assets/icons/personal-os.svg` (`0644`) |
| `/usr/share/doc/personal-os/OFL-Atkinson-Hyperlegible.txt` | `assets/fonts/Atkinson_Hyperlegible/OFL.txt` (`0644`) |
| `/usr/share/doc/personal-os/OFL-Pixelify-Sans.txt` | `assets/fonts/Atkinson_Hyperlegible,Pixelify_Sans/Pixelify_Sans/OFL.txt` (`0644`) |

Declared runtime dependencies in `DEBIAN/control` (and mirrored in `[package.metadata.packager.deb]`):

`libc6`, `libgcc-s1`, `libx11-6`, `libxcb1`, `libxkbcommon0`, `libwayland-client0`, `libgl1`, `xdg-desktop-portal`

**Data-safety contract:** The package defines no `postrm` script touching user homes. Upgrading or removing `personal-os` leaves `~/.personal_os/` untouched.

### Step 3: Build & Sign the APT Repository (for `apt update && apt upgrade`)

Once you have a GPG signing key (`gpg --full-generate-key` if you don't have one yet), run:

```bash
GPG_KEY_ID="your-key-id-or-email" ./scripts/build-apt-repo.sh
```

This generates `dist/apt-repo/` containing:
- `pool/main/*.deb`
- `dists/stable/main/binary-<arch>/Packages` and `Packages.gz`
- `dists/stable/Release`, `Release.gpg`, and `InRelease`
- `personal-os.gpg` (public key for users)

Host the contents of `dist/apt-repo/` on any static HTTPS host (such as GitHub Pages). End users only need to add it once:

```bash
curl -fsSL https://okeayomidepeter.github.io/PersonalOs/personal-os.gpg | sudo tee /etc/apt/keyrings/personal-os.gpg >/dev/null
echo "deb [signed-by=/etc/apt/keyrings/personal-os.gpg] https://okeayomidepeter.github.io/PersonalOs stable main" | sudo tee /etc/apt/sources.list.d/personal-os.list
sudo apt update && sudo apt install personal-os
```

After that, whenever you bump `version` in `Cargo.toml`, rebuild the `.deb`, re-run `scripts/build-apt-repo.sh`, and push `dist/apt-repo/` to your static host, users get updates via `sudo apt update && sudo apt upgrade` without building from source.

### Alternative: `cargo-packager` Metadata

[`Cargo.toml`](../Cargo.toml) also defines `[package.metadata.packager]` (`deb` and placeholder `nsis` sections) for future automated cross-platform packaging if `cargo-packager` is installed later.

---

## 5. Versioning

- Current crate version: `0.1.0` (defined in [`Cargo.toml`](../Cargo.toml), displayed in the top-right header via `env!("CARGO_PKG_VERSION")`, and read by `scripts/build-deb.sh`).
- SQLite schema version: `5` (mirrored in `PRAGMA user_version` and `schema_migrations`).
- Backup format version: `1` (`POSBACKUP` header format).
- No `CHANGELOG.md` or git tag release workflow exists yet.

---

## 6. Troubleshooting

| Symptom | Likely Cause & Fix |
| --- | --- |
| Fatal startup error dialog immediately on launch | Check `~/.personal_os/logs/personal-os.log`. Common causes: database created by a newer schema version (`UnsupportedSchema`), corrupted SQLite file, or non-directory occupying `~/.personal_os`. |
| File picker does not open on Linux | Ensure `xdg-desktop-portal` and a desktop portal backend (e.g., GTK/COSMIC/KDE) are installed and running. |
| Telegram token won't save | OS keyring service is unavailable or locked. Backups still work locally without Telegram. |
| Restored backup data does not appear immediately | Restart Personal OS after restoring so the live SQLite connection reopens the replaced database file. |
| Dock icon is generic on Wayland/X11 | Confirm the `.desktop` entry is installed in `/usr/share/applications/` with `StartupWMClass=personal-os` (matches `with_app_id("personal-os")` in `src/main.rs`) and refresh icon cache (`gtk-update-icon-cache`) if needed. |
| Forgotten backup passphrase | Passphrases are never stored anywhere. Without the exact passphrase, a `.posbackup` file cannot be decrypted. |
| `e2e_11_theme_accent_and_xp_toggle_persist_across_restart` panics in `cargo test` | Known `egui_kittest` harness issue: `PixelifySans` is not pre-registered before `build_ui_state` renders frame 0. Does not affect the running app. |
