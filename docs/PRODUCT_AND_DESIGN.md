# Product and Design Guide

This document explains **Personal OS** from the user's perspective—what every feature is for, how screens fit together, the core workflows, and the neo-brutalist retro-OS visual language implemented in the codebase.

For internal code structure, SQLite tables, and cryptography, see [`ARCHITECTURE.md`](ARCHITECTURE.md).

---

## 1. Product Purpose & Mental Model

Personal OS is a private, local-first desktop instrument for developing personal capabilities over years. It intentionally avoids the usual productivity-app traps:

- **No daily task manager.** Your existing daily planning workflow stays outside Personal OS.
- **No social features, accounts, cloud database, or AI coaching.**
- **No pre-populated sample content.** A fresh installation opens completely empty so the structure reflects your own life and work rather than someone else's syllabus.
- **No conflating activity with ability.** You can log projects, sessions, reviews, and trials—and optionally earn XP for doing them—but your **skill level (1–5)** only ever comes from a valid, non-voided *demonstrated assessment* backed by your own criteria and proof.

### How the concepts connect

```mermaid
flowchart LR
    Attr["Strength area<br/>(broad capability)"] --- Skill["Skill<br/>(specific ability)"]
    Skill --- Know["Knowledge<br/>(discipline, concept,<br/>model, resource, note)"]
    Skill --- Meth["Method<br/>(proposed -> testing<br/>-> adopted / retired)"]
    Skill --- Obj["Objective<br/>(desired outcome)"]
    Skill --- Proj["Project<br/>(larger body of work)"]
    Know --- Proj
    Skill --- Ass["Assessment<br/>(First guess or<br/>Shown in practice)"]
    Proof["Proof<br/>(text, file, URL,<br/>measurement, feedback)"] --- Ass
    Skill --- Rev["Review<br/>(reflection)"]
    Skill -.-> Sess["Engagement session<br/>(IN-CUP)"]
    Obj -.-> Sess
```

**Core example:** *Cooking everyday meals* (Skill) belongs to *Looking after a home* (Strength area), is supported by *How heat changes food* (Knowledge), practiced with *Prepare all ingredients before turning on the cooker* (Method), applied in *Cooking dinner for the family for a month* (Project), documented with *a photo and note about a meal that went well* (Proof), and evaluated as *Shown in practice, Level 2 (Functional)* (Assessment).

### Plain-Language Labels vs Code Identifiers

The UI uses plain words defined in [`src/ui/labels.rs`](../src/ui/labels.rs), while Rust types and SQLite tables retain the original domain names:

| UI Label | Internal Code / DB Name | Meaning |
| --- | --- | --- |
| **Strength area** | `Attribute` / `attributes` | Broad area of personal capability grouping related skills. Carries no score of its own. |
| **Skill** | `Competency` / `competencies` | Specific demonstrable ability that can be developed and assessed (1–5). |
| **Method** | `Technique` / `techniques` | Procedure used to develop a skill (`Proposed`, `Testing`, `Adopted`, `Rejected`, `Retired`). |
| **What good looks like** | `Rubric` / `rubric_json` | User-defined structured criteria attached to a skill (optional). |
| **First guess** | `AssessmentKind::Estimate` | Tentative starting judgement. Never establishes a demonstrated skill level. |
| **Shown in practice** | `AssessmentKind::Demonstrated` | Evidence-backed evaluation that determines the displayed skill level. |
| **Proof** | `Evidence` / `evidence` | Observable record (text, file, URL, measurement, feedback) linked to assessments. |
| **Mark as a mistake** | `void_assessment` | Marks an assessment void with a reason instead of deleting history. |

> **Known terminology mismatch:** A few screens—notably [`src/ui/help.rs`](../src/ui/help.rs), [`src/ui/onboarding.rs`](../src/ui/onboarding.rs), and older tab/header strings inside `capabilities.rs` and `development.rs`—still display the internal words (`Attribute`, `Competency`, `Technique`, `Rubric`, `Evidence`, `Void`) alongside the newer plain-language labels from `labels.rs`. Aligning every remaining string is an open polish item.

### Competency Level Scale

Defined in [`src/ui/components/teaching.rs`](../src/ui/components/teaching.rs) and `docs/` product rules:

| Level | Label | Meaning |
| ---: | --- | --- |
| 0 | **Unassessed** | No demonstrated assessment is recorded. |
| 1 | **Foundational** | Can explain or perform basic elements with substantial support. |
| 2 | **Functional** | Can perform routine examples with limited support. |
| 3 | **Proficient** | Can perform independently in normal contexts. |
| 4 | **Advanced** | Can handle complexity, adapt, and explain trade-offs. |
| 5 | **Specialist / Expert** | Demonstrates reliable depth, transfer, and judgement across difficult contexts. |

---

## 2. Navigation & Shell Structure

The application shell is rendered in [`src/ui/layout.rs`](../src/ui/layout.rs) with sidebar definitions in [`src/ui/navigation.rs`](../src/ui/navigation.rs):

- **Top header bar** (56 px tall, filled with the user's accent colour and automatic dark/light foreground contrast):
  - Current page title (left).
  - Global actions (right): **`Focus active`** (only visible when an IN-CUP session is running), **`Quick Add`** (`Ctrl+N`), **`Search`** (`Ctrl+K`), **`Time Horizon`** (toggles the separate native window), and the app version string.
- **Persistent left sidebar** (224 px wide, collapses to 64 px icon-only rail with hover tooltips below 840 px window width):
  - **Primary group:** `Home`, `Skills`, `Map`, `History`
  - *Separator*
  - **Secondary group:** `Knowledge`, `Methods`, `Projects`, `Engagement`, `Help`, `Settings`
- **Main content area:** Warm paper (`#f4efe2`) in Light mode or deep slate (`#1d1e26`) in Dark mode, constrained to `1080 px` max content width with vertical scrolling.
- **Outer window border:** 3 px solid border rendered around the content rect (`#3f8f8a` in Light, `#10231f` in Dark).

### Global Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` / `Cmd+N` | Open **Quick Add** dialog |
| `Ctrl+K` / `Cmd+K` | Open **Global Search** dialog |
| `Esc` | Close Quick Add or Global Search |

---

## 3. Screens, Features & Workflows

### 3.1 Home (`Page::Overview`)

<!-- SCREENSHOT: home-overview-light.png
Capture: Open the Home screen in Light theme with sample personal records populated.
Show: Accent header, full left sidebar with pixel icons and labels, 4 coloured count tiles, and recently updated skills with 5 level boxes and Open buttons.
-->

![Home screen in light theme](assets/screenshots/home-overview-light.png)

<!-- SCREENSHOT: home-overview-dark.png
Capture: Switch to Dark theme in Settings and open the Home screen with the same populated records.
Show: Dark slate canvas, cream outlines, bright count tiles with dark text, and automatic contrast on the accent header.
-->

![Home screen in dark theme](assets/screenshots/home-overview-dark.png)

- **Purpose:** Calm development snapshot built solely from real SQLite counts—no fake metrics or streaks.
- **Elements:**
  - Four neo-brutalist count tiles: **Strength areas** (`#ffd23f`), **Skills** (`#8fe3b0`), **Knowledge** (`#a9c8ff`), **Projects** (`#ffb4d0`), always rendered with `#141414` text for strong contrast.
  - Optional **XP balance** tile when `Show XP` is enabled in Settings.
  - **Recently updated skills** panel (top 5): each row displays the skill name, five level boxes (dashed outline when unassessed or estimate-only; accent-filled when demonstrated), the level text, and an **`Open`** button jumping directly to that skill.
  - **Active techniques** panel when any method is in `Testing` or `Adopted`.
- **Empty state:** Clean prompt inviting you to create your first strength area, skill, knowledge item, or method (plus a button to open Help).

<!-- SCREENSHOT: home-empty-state.png
Capture: Open Home on a fresh empty database after skipping onboarding.
Show: The empty-state panel with hard offset shadow, primary action button, and secondary creation buttons.
-->

![Home empty state](assets/screenshots/home-empty-state.png)

### 3.2 First-Run Onboarding

Implemented in [`src/ui/onboarding.rs`](../src/ui/onboarding.rs). On first launch (`onboarding_completed = 0`), a 9-step centered modal explains the conceptual model:

1. Welcome to Personal OS
2. The Development Model
3. Attributes & Competencies
4. Knowledge & Techniques
5. Assessments & Evidence
6. Objectives & Projects
7. Progression & XP
8. IN-CUP & Time Horizon
9. You're Ready

Includes **Back**, **Skip**, **Continue**, and **Finish**. Completing or skipping persists `onboarding_completed = 1` in `app_settings`. Onboarding never creates any records, and can be restarted anytime from **Help** or **Settings**.

<!-- SCREENSHOT: onboarding-modal.png
Capture: Open the onboarding modal at Step 2 or Step 5.
Show: Progress indicator, step heading, concise explanation, Back, Skip, and Continue buttons.
-->

![Onboarding modal](assets/screenshots/onboarding-modal.png)

### 3.3 Skills & Strength Areas (`Page::Capabilities`)

Implemented in [`src/ui/capabilities.rs`](../src/ui/capabilities.rs) with two tabs: **Attributes** (`Strength areas`) and **Competencies** (`Skills`).

- **List & detail panes** scroll independently so long detail content never strands the left list.
- **Strength areas** support creating, editing, archiving/restoring, filtering, sorting, and viewing linked skills with their derived demonstrated level and real assessment activity (none, estimate only, or demonstrated).
- **Skills** support creating (no rubric required!), editing, archiving/restoring, linking to multiple strength areas, and adding **Prerequisite** (directed), **Subskill** (directed), or **Related** (symmetric) skill links.
- **Skill Detail Tabs:**
  1. **Summary:** Description, neutral completeness record (`Attribute`, `What good looks like`, `Assessments`, `Proof`—showing `Set` or quick `Add` buttons with no percentages or nags), linked strength areas, related skills, and clickable connection chips for Knowledge, Methods, Objectives, Projects, Reviews, and Engagement sessions.
  2. **What good looks like (Rubric):** Structured criterion editor—add, edit, reorder, and remove criteria (name, optional description, optional weight) with validation and zero raw JSON exposure. Existing historical assessments keep their immutable `rubric_snapshot_json`.
  3. **Assessments:** Clear separation between **First guess** (`Estimate`) and **Shown in practice** (`Demonstrated`), strict date validation with a **`Today`** button, optional confidence (1–5) and summary under **More details**, optional proof attachment saved in the same database transaction, and append-only history where mistakes are voided with a reason rather than deleted.
  4. **Proof:** Create, view, edit, link/unlink to assessments, and delete unlinked proof (linked proof explains why deletion is blocked). Uses native file chooser (`rfd`) for local file paths.

<!-- SCREENSHOT: skills-detail-summary.png
Capture: Open Skills and select a skill linked to a strength area, knowledge item, method, and project on the Summary tab.
Show: Split list/detail panes, header with name/status/level, 4 tabs, completeness record bar, and clickable connection chips.
-->

![Skill detail summary view](assets/screenshots/skills-detail-summary.png)

<!-- SCREENSHOT: skills-rubric-editor.png
Capture: Switch to the What good looks like (Rubric) tab with 2–3 criteria configured.
Show: Structured criterion rows with name, description, weight, reorder and remove controls, and no raw JSON.
-->

![Structured rubric editor](assets/screenshots/skills-rubric-editor.png)

<!-- SCREENSHOT: skills-assessment-form.png
Capture: Open the Assessments tab showing the recording form and at least one historical entry.
Show: Estimate vs Demonstrated choice, level selector, validated date field with Today button, More details section, and history entries.
-->

![Assessment recording and history](assets/screenshots/skills-assessment-form.png)

### 3.4 Map (`Page::Map`)

Implemented in [`src/ui/map.rs`](../src/ui/map.rs) backed by [`src/services/map_service.rs`](../src/services/map_service.rs).

- **Fixed 4-column deterministic layout** (no bouncy physics, predictable positions):
  1. `Strength areas`
  2. `Skills` (focused skill + siblings in the same strength area in Wider mode + related skills)
  3. `Linked to this skill` (Knowledge, Methods, Projects, Objectives, up to 6 Assessments)
  4. `Proof` (shown in **Wider** mode when `Assessments & Proof` is enabled)
- **Navigation & controls:**
  - **`Focus:` dropdown** lets you jump to any active skill (or archived skills when `Show archived` is on).
  - **`Direct links` / `Wider`** controls neighbourhood depth (`1` vs `2`).
  - **Type toggles** filter Strength areas, Knowledge, Methods, Projects & Objectives, Assessments & Proof, and `Show archived`.
  - **`Fit view`** resets pan/zoom inside `egui::Scene` (`0.25×`–`2.0×`).
  - **Clicking a node** selects it (enabling **`Open <Kind>`**); clicking a non-focused skill also refocuses the map on it. Opening an Assessment or Proof node jumps straight to the focused skill's `Assessments` or `Proof` tab.
  - **Long titles** truncate to 20 chars with `...` and show the full title + subtitle on hover. If a skill has more than 6 assessments, the canvas displays `+N more assessments`.
  - **`Text list` mode** swaps the canvas for an accessible vertical list of connection chips with inline **`Open`** buttons.
- **Caching:** Reloads only when `dirty` (focus/depth/archive toggle or returning to the Map page after switching tabs/pages), not every frame. Falls back gracefully to the most recently updated active skill if a previously focused skill is missing or hidden by the archive filter.

<!-- SCREENSHOT: map-skill-neighborhood.png
Capture: Open Map in Wider mode focused on a connected skill.
Show: Focus dropdown, checkboxes, all 4 columns, connecting lines, node subtitles, and Open button.
-->

![Map skill neighbourhood](assets/screenshots/map-skill-neighborhood.png)

<!-- SCREENSHOT: map-text-list.png
Capture: Check Text list on the Map screen.
Show: Vertical list of connection chips with inline Open buttons.
-->

![Map text list mode](assets/screenshots/map-text-list.png)

### 3.5 Knowledge (`Page::Knowledge`)

Implemented in [`src/ui/knowledge.rs`](../src/ui/knowledge.rs). Academic subjects (Mathematics, Physics, Psychology, etc.) belong here—not as Strength areas.

- **Five fixed kinds:** `Discipline`, `Concept`, `Model`, `Resource`, `Note`.
- Search, kind filter, archive/restore, typed item-to-item relations (directed or symmetric), multi-skill linking, and a reverse list of **Linked projects** (archived projects are tagged `· Archived`).
- Dialog uses `form_dialog` with `More details` for body, source URL, and local file (picked via `rfd`).

<!-- SCREENSHOT: knowledge-library.png
Capture: Open Knowledge with 3+ items of mixed kinds and one selected.
Show: Kind filter, search bar, list pane, and selected item detail including linked skills and projects.
-->

![Knowledge library](assets/screenshots/knowledge-library.png)

### 3.6 Methods & Trials (`Page::Techniques`)

Implemented in [`src/ui/techniques.rs`](../src/ui/techniques.rs).

- Tracks methods through five lifecycle states: `Proposed`, `Testing`, `Adopted`, `Rejected`, `Retired`.
- Rejected/retired methods can be reopened as `Proposed` without losing trial history.
- Each trial logs date, notes, and outcome; completing a trial can award XP if enabled.

<!-- SCREENSHOT: methods-trials.png
Capture: Open Methods with a method in Testing or Adopted selected and at least 2 trials logged.
Show: Status filter, lifecycle controls, procedure text, and trial history.
-->

![Methods and trial history](assets/screenshots/methods-trials.png)

### 3.7 Projects, Objectives & Cross-Entity Overviews (`Page::Development`)

Implemented in [`src/ui/development.rs`](../src/ui/development.rs) with four tabs: `Projects`, `Objectives`, `Assessments`, `Evidence`.

- **Projects** & **Objectives** open in shared `form_dialog` modals with `More details` (status, start/target dates with `Today` buttons, notes), link to skills (and knowledge for projects), and Objective detail displays linked engagement sessions.
- **Assessments** & **Evidence** tabs provide cross-skill visibility into all assessments and proof records without duplicating the skill-level editor.

<!-- SCREENSHOT: projects-objectives.png
Capture: Open Projects tab with one active project selected and linked to skills/knowledge.
Show: Four tabs, project list, status badge, and linked items.
-->

![Projects and Objectives view](assets/screenshots/projects-objectives.png)

### 3.8 Engagement Sessions — IN-CUP (`Page::Engagement`)

Implemented in [`src/ui/engagement.rs`](../src/ui/engagement.rs).

- Structured around the five IN-CUP factors: **Interest**, **Novelty**, **Challenge**, **Urgency**, and **Passion**.
- Users select factors (with optional intervention notes), optionally link an Objective or Skill, set a planned duration, and start a session (SQLite enforces at most one active session at a time).
- While active, the top header shows a single **`Focus active`** button and the page highlights a large monospace elapsed timer (`24.0` px) with **Complete**, **Partial**, and **Interrupt** actions.
- Completed sessions can be rated for helpfulness (1–5) and reflected on with outcome notes; session history cards show linked Objective and Skill names.

<!-- SCREENSHOT: engagement-active-session.png
Capture: Start an IN-CUP session and keep the Engagement page open.
Show: Focus active button in the top header, large elapsed timer, selected factors with notes, and completion actions.
-->

![Active IN-CUP engagement session](assets/screenshots/engagement-active-session.png)

### 3.9 History (`Page::History`)

Implemented in [`src/ui/history.rs`](../src/ui/history.rs).

- Chronological **Reviews** (created via modal dialog with date picker, body, and optional skill links) shown alongside the optional **XP event ledger** (hidden when `Show XP` is unchecked in Settings).
- XP values awarded once per source record:

| Action | XP |
| --- | ---: |
| Project completed | 25 |
| Demonstrated assessment recorded | 15 |
| Engagement session completed | 10 |
| Technique trial completed | 5 |
| Review created | 5 |

<!-- SCREENSHOT: history-reviews-xp.png
Capture: Open History with Show XP enabled, at least 2 reviews, and several XP events.
Show: Reviews list, selected review detail, XP balance, and event ledger.
-->

![History with reviews and XP ledger](assets/screenshots/history-reviews-xp.png)

### 3.10 Time Horizon (Separate Native Window)

Implemented in [`src/ui/time_horizon.rs`](../src/ui/time_horizon.rs) backed by [`src/services/time_horizon_service.rs`](../src/services/time_horizon_service.rs).

- Opens as an independent native OS viewport (minimum size `480×360`), with proper `close_requested` lifecycle tracking so closing Time Horizon never closes the main app, no duplicate windows spawn, and reopening works cleanly.
- Displays `< Prev`, `Current`, `Next >`, `Close`, live countdown to next January 1, percent elapsed, and a **371-cell annual calendar grid** with square cells that scale to both window width and height (`6–28 px`).
- Automatically rotates from **landscape (`53×7`)** to **portrait (`7×53`)** whenever the window is taller than it is wide.
- Distinct neo-brutalist day states: **Elapsed** (`tile_mint` with dark outline), **Today** (user accent + thicker border), **Remaining** (`surface_raised` with subtle outline), plus hover tooltip showing exact date and state.

<!-- SCREENSHOT: time-horizon-landscape.png
Capture: Open Time Horizon sized wider than tall (e.g., 820×420).
Show: Year header, navigation buttons, countdown, percent elapsed, and 53×7 square-cell grid.
-->

![Time Horizon window in landscape layout](assets/screenshots/time-horizon-landscape.png)

<!-- SCREENSHOT: time-horizon-portrait.png
Capture: Resize Time Horizon taller than wide (e.g., 480×620).
Show: Grid rotated into 7×53 portrait layout with square cells.
-->

![Time Horizon window in portrait layout](assets/screenshots/time-horizon-portrait.png)

### 3.11 Help (`Page::Help`) & Settings (`Page::Settings`)

- **Help** ([`src/ui/help.rs`](../src/ui/help.rs)): Glossary of core terms, field guides (rubric snapshots, assessment types & voiding, evidence relationships, competency links, technique transitions), and a **`Restart onboarding guide`** button.
- **Settings** ([`src/ui/settings.rs`](../src/ui/settings.rs)):
  - **Appearance:** Light / Dark toggle, 6 accent presets (`Default Blue #6B91FF`, `Emerald #58A982`, `Amber #D6A34D`, `Coral #E16B70`, `Violet #8B7BFF`, `Sky #38BDF8`), and a native RGB colour picker button (`color_edit_button_srgb`). Foreground text on accent-filled elements adjusts automatically for contrast.
  - **Behaviour:** `Show XP balance and events` toggle.
  - **Data & Encrypted Backup:** Displays `~/.personal_os/` paths, **`Open data folder`** (uses `xdg-open` on Linux, `open` on macOS, `explorer` on Windows), local encrypted `.posbackup` create/restore controls with passphrase input and file chooser.
  - **Optional Telegram Backup:** Bot token (stored in OS keyring—never in SQLite or logs), chat ID, file ID, test connection, upload encrypted archive, download & restore.

<!-- SCREENSHOT: settings-appearance-backup.png
Capture: Open Settings showing Appearance and Data & Encrypted Backup sections.
Show: Light/Dark mode buttons, accent presets, colour picker, Show XP toggle, ~/.personal_os paths, Open data folder, and backup controls.
-->

![Settings appearance and backup](assets/screenshots/settings-appearance-backup.png)

### 3.12 Quick Add & Global Search

- **Quick Add (`Ctrl+N`)** clamps width to fit narrow viewports and opens the actual creation dialog for the selected type (guiding you to pick a skill first when creating an assessment).
- **Global Search (`Ctrl+K`)** searches across Attributes, Skills, Knowledge, Methods, Objectives, Projects, and Reviews via `search_service` and jumps directly to the matching item.

<!-- SCREENSHOT: quick-add-dialog.png
Capture: Press Ctrl+N over Home to open Quick Add.
Show: Clamped neo-brutalist dialog frame and entity type choices.
-->

![Quick Add dialog](assets/screenshots/quick-add-dialog.png)

---

## 4. The Neo-Brutalist Retro-OS Design System

Personal OS does not use "brutalism" as a buzzword for ugly raw widgets. In this app, **neo-brutalist + retro OS** means every surface makes its boundaries, affordances, and hierarchy unmistakably legible at a glance:

- **No fuzzy elevation.** Depth comes strictly from solid 4 px offset shadows (`blur: 0, spread: 0`) and 3 px outlines—never gradients, blur, or glassmorphism.
- **No accidental softness.** All corners are strictly square (`CornerRadius::ZERO`).
- **Tactile feedback.** Buttons physically shift down-right into their shadow when pressed, while keeping a clear focus outline for keyboard navigation.
- **Restrained colour budgeting.** The user's accent colour drives only key focal elements (top header bar, selected sidebar item, primary CTA buttons, filled level boxes, active highlight), while canvas and surfaces stay calm paper or deep slate.

All tokens live in [`src/ui/theme.rs`](../src/ui/theme.rs). Screen modules consume `ThemeTokens` instead of hard-coding colours.

### Colour Palettes

| Token | Light Mode | Dark Mode | Usage |
| --- | --- | --- | --- |
| `bg` | `#f4efe2` (warm paper) | `#1d1e26` (deep slate) | Main content canvas |
| `sidebar_bg` | `#e7dfca` | `#171820` | Navigation sidebar |
| `surface` | `#ffffff` | `#2b2e3b` | Panels, modals, secondary buttons |
| `text_primary` | `#141414` | `#f4efe2` | Primary text |
| `border_strong` | `#141414` | `#f4efe2` | 3 px structural outlines |
| `shadow` | `#141414` | `#000000` | 4 px hard offset shadows |
| `panel_header` | `#141414` | `#000000` | Panel header token |
| `outer_border` | `#3f8f8a` | `#10231f` | 3 px window frame border |
| `tile_yellow` | `#ffd23f` | `#ffd23f` | Home count tile (Strength areas) |
| `tile_mint` | `#8fe3b0` | `#8fe3b0` | Home count tile (Skills) & Time Horizon elapsed |
| `tile_sky` | `#a9c8ff` | `#a9c8ff` | Home count tile (Knowledge) |
| `tile_pink` | `#ffb4d0` | `#ffb4d0` | Home count tile (Projects) |
| `tile_text` | `#141414` | `#141414` | High-contrast text on coloured tiles |

### Typography

Fonts are bundled directly inside the binary from `assets/fonts/` using `include_bytes!` (no reliance on installed system fonts):

- **Pixelify Sans** (`PixelifySans-VariableFont_wght.ttf`) — Headings and tile counters only (`Typography::page_title`, `section_heading`, `card_title`, header title). Gives the retro-OS personality without hurting long-form reading.
- **Atkinson Hyperlegible** (`AtkinsonHyperlegible-Regular.ttf`) — Everything else, including body text, buttons, labels, and numbers (high-legibility font originally designed for low-vision clarity).

### Pixel Icon Set

All 16 interface icons in [`src/ui/icons.rs`](../src/ui/icons.rs) are defined as **12×12 binary bitmaps** and painted onto crisp integer rects via `egui::Painter`—no emoji, no mixed icon libraries, and no external icon fonts. Sidebar slots render them at `16×16` px so strokes stay bold and crisp.

### Spacing, Shapes & Reusable Components

- **Spacing scale (`Spacing`):** `4 / 8 / 12 / 16 / 24 / 32 px` (`CONTENT_MAX_WIDTH = 1080`, `HEADER_HEIGHT = 56`, `SIDEBAR_WIDTH = 224`, `SIDEBAR_COLLAPSED_WIDTH = 64`).
- **Stroke & shadow:** `OUTLINE_WIDTH = 3.0`, `SHADOW_OFFSET = 4.0`, `CornerRadius::ZERO`.
- **Shared components (`src/ui/components/`):**
  - `buttons.rs` — `primary_button`, `secondary_button`, `ghost_button`, `danger_button`, `nav_item_button`
  - `cards.rs` — `page_header`, `section_panel`, `colored_metric_tile`, `metric_tile`
  - `form.rs` — `form_dialog` (`egui::Modal` with scrolling body & sticky footer), `form_field`, `date_field` (validated + `Today` button), `choice_field`, `more_details`, `file_picker_field` (`rfd`)
  - `confirm_dialog.rs` — Confirmation prompt component
  - `empty_state.rs` — `empty_state_panel`
  - `status_badge.rs` — `badge` with semantic tones
  - `teaching.rs` — `connection_chip`, `teaching_empty_state`, `how_it_fits_together`, spec-aligned help strings

<!-- SCREENSHOT: form-dialog-more-details.png
Capture: Open the New knowledge item or New project dialog with More details expanded.
Show: Square 3 px modal outline, required markers, Today button or file picker, and fixed Save/Cancel footer.
-->

![Shared form dialog component](assets/screenshots/form-dialog-more-details.png)

### Responsive Layout (COSMIC & Tiling Windows)

Both the main window and Time Horizon allow shrinking down to **`480×360`**. Below `840 px` width, the sidebar collapses to its `64 px` icon-only rail with hover tooltips; toolbars wrap via `horizontal_wrapped`; modal dialogs clamp width to `(viewport_width - 32.0).clamp(280.0, 580.0)` with scrollable bodies and fixed Save/Cancel footers; and Time Horizon switches to `7×53` portrait layout when taller than wide.

<!-- SCREENSHOT: narrow-cosmic-683x768.png
Capture: Resize the main window to 683×768 on Home or Skills.
Show: Collapsed 64 px icon rail and wrapped/readable controls with nothing cut off.
-->

![Narrow half-screen layout at 683x768](assets/screenshots/narrow-cosmic-683x768.png)

---

## 5. States, Accessibility & Known UX Gaps

- **Empty states:** Every primary module opens into a clean empty state without seeded content. `teaching_empty_state` in `components/teaching.rs` also provides a collapsible *"See how it fits together"* example chain (currently wired on Map).
- **Loading & background states:** Local encrypted backup/restore and Telegram uploads/downloads run on a worker thread so the UI remains responsive and displays status text in Settings.
- **Error states:** Validation errors show inline near fields (`form_field`) or in per-screen feedback banners (`Feedback`), preserving entered text when submission fails. Fatal startup errors print to stderr **and** show a native `rfd::MessageDialog`.
- **Accessibility:** Widget info metadata (`WidgetInfo::labeled`, `WidgetInfo::selected`) is set on custom buttons, focus outlines render on focused buttons, AccessKit is enabled in `eframe`, and Map provides a full **`Text list`** mode.
- **Known UX / design gaps (honest snapshot):**
  - Unsaved-change *"Discard changes?"* confirmation is not yet wired across every form dialog and rubric tab switch.
  - Permanent proof deletion does not yet show a separate confirmation dialog everywhere.
  - Some screens (`help.rs`, `onboarding.rs`, parts of `capabilities.rs` / `development.rs`) still mix older domain terms (`Competency`, `Attribute`, `Technique`, `Evidence`) with the newer plain-language labels in `labels.rs`.
  - No user-configurable font-size / UI-scale setting exists yet.
  - `src/ui/settings.rs` still spawns `xdg-open` / `open` / `explorer` directly for **Open data folder**.
