# Security Policy

## Supported Versions

Personal OS is currently in pre-release (`0.1.x`). Security fixes are applied to the latest commit on the main branch.

## Reporting a Vulnerability

If you find a security issue—especially around backup encryption, credential handling, SQLite query safety, or file handling—please **do not** open a public issue with exploit details.

Instead, report it privately to the repository maintainer (for example via GitHub Private Vulnerability Reporting once enabled, or direct contact with the maintainer) with:

- A clear description of the issue and affected files.
- Steps to reproduce or a minimal proof of concept.
- Any potential impact on user data, passphrases, or stored tokens.

## Security Model Summary

- **Local-only database:** User records live in `~/.personal_os/personal_os.sqlite3` (unencrypted SQLite with `0o600` permissions on Unix).
- **Encrypted backups (`.posbackup`):** Snapshots are encrypted with **Argon2id** + **XChaCha20-Poly1305** before leaving the device, with a 72-byte authenticated header. Passphrases are never stored or logged.
- **Telegram bot token:** Stored in the OS keyring (`keyring`), never in SQLite, settings, or log files.
- **Memory & code safety:** The crate enforces `#![forbid(unsafe_code)]`, parameterised SQL queries, and `zeroize` for passphrases and derived keys.
