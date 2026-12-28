# Screenshot Checklist

All visual assets in this documentation are captured manually and placed in [`docs/assets/screenshots/`](docs/assets/screenshots/).

**General capture guidelines:**
- Use a **temporary/test dataset** with realistic, clearly non-sensitive entries (never capture personal secrets, Telegram tokens, or backup passphrases).
- Capture at **`1366×768`** unless a row specifically asks for a smaller size.
- Save each image as a crisp **PNG** matching the exact filename below inside `docs/assets/screenshots/`.
- Keep the default **Blue** accent (`#6B91FF`) for Light/Dark comparison shots unless specified otherwise.

---

## Essential Screenshots

| # | Filename | Screen & State | Must Be Visible | Used In |
| --- | --- | --- | --- | --- |
| 1 | `home-overview-light.png` | **Home** — Light theme, populated DB (≥1 strength area, ≥3 skills with mixed levels incl. unassessed and demonstrated, ≥1 knowledge item, ≥1 project) | Accent top header, full sidebar (12×12 pixel icons + labels), 4 coloured count tiles (`Strength areas`, `Skills`, `Knowledge`, `Projects`), recently updated skills with 5 level boxes (dashed for unassessed, filled for demonstrated) and `Open` buttons | `README.md`, `docs/PRODUCT_AND_DESIGN.md` |
| 2 | `home-overview-dark.png` | **Home** — Dark theme, same populated DB | Dark slate canvas (`#1d1e26`), cream outlines (`#f4efe2`), bright count tiles with dark text (`#141414`), automatic contrast on header | `README.md`, `docs/PRODUCT_AND_DESIGN.md` |
| 3 | `home-empty-state.png` | **Home** — Fresh empty DB (after skipping onboarding) | Empty-state panel with hard offset shadow, primary action button, secondary creation buttons (`Create a competency`, `Add a knowledge item`, etc.) | `docs/PRODUCT_AND_DESIGN.md` |
| 4 | `onboarding-modal.png` | **Onboarding** — Step 2 ("The Development Model") or Step 5 ("Assessments & Evidence") | Progress text, title, body explanation, `Back`, `Skip`, and `Continue` buttons | `docs/PRODUCT_AND_DESIGN.md` |
| 5 | `skills-detail-summary.png` | **Skills** — Skill selected, `Summary` tab, linked to at least 1 strength area, 1 knowledge item, 1 method, and 1 project | Independent scrolling list & detail panes, header (name, status, demonstrated level), 4 tabs (`Summary`, `What good looks like`, `Assessments`, `Proof`), completeness record bar, clickable connection chips | `docs/PRODUCT_AND_DESIGN.md` |
| 6 | `skills-rubric-editor.png` | **Skills** — `What good looks like` tab with 2–3 criteria | Structured criterion rows (name, description, weight, reorder/remove controls) with **no** raw JSON | `docs/PRODUCT_AND_DESIGN.md` |
| 7 | `skills-assessment-form.png` | **Skills** — `Assessments` tab showing record form + at least 1 historical entry (plus 1 Estimate if possible) | Distinction between `First guess` (Estimate) and `Shown in practice` (Demonstrated), level selector (1–5), date field with `Today` button, `More details` expander, assessment history list | `docs/PRODUCT_AND_DESIGN.md` |
| 8 | `map-skill-neighborhood.png` | **Map** — `Wider` mode focused on a well-connected skill (1 strength area, 1 sibling or related skill, 1 knowledge item, 1 method, 1 project, 1 assessment with proof) | `Focus:` dropdown, type checkboxes, `Show archived` toggle, `Text list` toggle, `Fit view` button, all 4 columns (`Strength areas`, `Skills`, `Linked to this skill`, `Proof`), connecting lines, node subtitles | `README.md`, `docs/PRODUCT_AND_DESIGN.md`, `docs/ARCHITECTURE.md` |
| 9 | `knowledge-library.png` | **Knowledge** — Populated library (≥3 items of different kinds) with one selected | Kind filter, search bar, list pane, detail pane showing kind/status badges, description, linked skills, and linked projects | `docs/PRODUCT_AND_DESIGN.md` |
| 10 | `methods-trials.png` | **Methods** — One method in `Testing` or `Adopted` selected with ≥2 recorded trials | Status filter, lifecycle transition controls, procedure text, trial history | `docs/PRODUCT_AND_DESIGN.md` |
| 11 | `projects-objectives.png` | **Projects** — `Projects` tab with 1 active project selected and linked to skills/knowledge | Tabs (`Projects`, `Objectives`, `Assessments`, `Evidence`), project list, status badge, linked skills & knowledge | `docs/PRODUCT_AND_DESIGN.md` |
| 12 | `engagement-active-session.png` | **Engagement** — Active IN-CUP session running | Single `Focus active` button in top header, large elapsed timer, selected IN-CUP factors with notes, `Complete` / `Partial` / `Interrupt` actions | `docs/PRODUCT_AND_DESIGN.md` |
| 13 | `history-reviews-xp.png` | **History** — Populated with ≥2 reviews and several XP events (`Show XP` enabled) | Reviews list + selected review detail, XP balance & ledger entries | `docs/PRODUCT_AND_DESIGN.md` |
| 14 | `time-horizon-landscape.png` | **Time Horizon** — Separate native window sized wider than tall (e.g., `820×420`) | Year heading + `< Prev` / `Current` / `Next >` / `Close` buttons, countdown to Jan 1, percent elapsed, `53×7` square-cell grid showing elapsed, today, and remaining days | `docs/PRODUCT_AND_DESIGN.md` |
| 15 | `settings-appearance-backup.png` | **Settings** — Scrolled to show Appearance + Data & Encrypted Backup | Light/Dark toggle, accent presets, colour picker button, `Show XP` checkbox, `~/.personal_os` paths, `Open data folder`, local backup controls | `docs/PRODUCT_AND_DESIGN.md` |

---

## Optional Screenshots (Helpful Extras)

| # | Filename | Screen & State | Must Be Visible | Used In |
| --- | --- | --- | --- | --- |
| 16 | `time-horizon-portrait.png` | **Time Horizon** — Resized taller than wide (e.g., `480×620`) | Grid automatically rotated into `7×53` portrait layout with square cells | `docs/PRODUCT_AND_DESIGN.md` |
| 17 | `narrow-cosmic-683x768.png` | **Main window** — Resized to `683×768` (half-screen tiling) on **Home** or **Skills** | Sidebar collapsed to `64px` icon rail, no cut-off header or primary controls | `docs/PRODUCT_AND_DESIGN.md` |
| 18 | `quick-add-dialog.png` | **Quick Add** modal open (`Ctrl+N`) over Home | Clamped modal frame, entity type choices | `docs/PRODUCT_AND_DESIGN.md` |
| 19 | `map-text-list.png` | **Map** with `Text list` checked | Accessible list of connection chips with inline `Open` buttons | `docs/PRODUCT_AND_DESIGN.md` |
| 20 | `form-dialog-more-details.png` | **New knowledge item** or **New project** dialog with `More details` expanded | Neo-brutalist `egui::Modal` frame, required markers, `Today` button or file picker, fixed Save/Cancel footer | `docs/PRODUCT_AND_DESIGN.md` |

---

## Progress Tracker

- [ ] `home-overview-light.png`
- [ ] `home-overview-dark.png`
- [ ] `home-empty-state.png`
- [ ] `onboarding-modal.png`
- [ ] `skills-detail-summary.png`
- [ ] `skills-rubric-editor.png`
- [ ] `skills-assessment-form.png`
- [ ] `map-skill-neighborhood.png`
- [ ] `knowledge-library.png`
- [ ] `methods-trials.png`
- [ ] `projects-objectives.png`
- [ ] `engagement-active-session.png`
- [ ] `history-reviews-xp.png`
- [ ] `time-horizon-landscape.png`
- [ ] `settings-appearance-backup.png`
- [ ] `time-horizon-portrait.png` *(optional)*
- [ ] `narrow-cosmic-683x768.png` *(optional)*
- [ ] `quick-add-dialog.png` *(optional)*
- [ ] `map-text-list.png` *(optional)*
- [ ] `form-dialog-more-details.png` *(optional)*
