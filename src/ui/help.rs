use crate::domain::settings::RgbColor;
use crate::ui::components::buttons::secondary_button;
use crate::ui::components::cards::{page_header, section_panel};
use crate::ui::theme::{Spacing, ThemeTokens, Typography};

const GLOSSARY: &[(&str, &str)] = &[
    (
        "Strength area (Attribute)",
        "A broad area of your life or capability—like Cooking & Home or Communication—that groups related skills together.",
    ),
    (
        "Skill (Competency)",
        "A specific ability you can practice, improve, and demonstrate—like cooking everyday meals or giving a clear talk.",
    ),
    (
        "Knowledge",
        "Subjects, ideas, frameworks, books, articles, and personal notes you collect to support your skills.",
    ),
    (
        "Method (Technique)",
        "A practical habit, routine, or approach you try out to build a skill. Methods move through Proposed, Testing, Adopted, Rejected, and Retired.",
    ),
    (
        "What good looks like (Rubric)",
        "Your own checklist of what separates basic work from strong work for a skill.",
    ),
    (
        "Assessment",
        "A dated rating of a skill from 1 to 5—either a First guess or Shown in practice.",
    ),
    (
        "Proof (Evidence)",
        "Something real that backs up an assessment: a short note, a file or photo, a link, a measurement, or feedback from someone else.",
    ),
    (
        "Objective",
        "A specific outcome or milestone you want to reach.",
    ),
    (
        "Project",
        "A larger piece of real-world work where you put your skills and knowledge into practice.",
    ),
    (
        "XP",
        "An optional activity counter for finished actions. It never sets or raises your skill level.",
    ),
    (
        "Skill level",
        "Your current level (1–5), taken from your most recent valid Shown in practice assessment—never from a First guess or XP.",
    ),
    (
        "IN-CUP",
        "Interest, Novelty, Challenge, Urgency, and Passion—five cues to help you focus during a work session.",
    ),
    (
        "Time Horizon",
        "A separate calendar window showing how much of the year has passed and how many days remain.",
    ),
];

const FIELD_GUIDES: &[(&str, &str)] = &[
    (
        "What good looks like & Snapshots",
        "Each skill can have its own checklist of criteria. Whenever you record an assessment, Personal OS saves a copy of the checklist as it was that day—so updating your standards later never rewrites your past.",
    ),
    (
        "First guess vs Shown in practice",
        "Use First guess for a rough starting estimate (it stays marked as a guess and won't set your skill level). Use Shown in practice when you have real work or proof to back up a rating from 1 to 5. If you make a mistake, mark it as a mistake with a short note instead of erasing history.",
    ),
    (
        "Linking Proof",
        "A piece of proof can support one or more assessments. If you move or delete a file on your computer, your note stays intact with a gentle reminder that the file moved.",
    ),
    (
        "Connecting Skills & Other Items",
        "A skill can belong to several strength areas, and skills can connect as Prerequisites, Subskills, or Related skills. Projects, Objectives, Knowledge, Methods, and Reviews can all link to the skills they involve.",
    ),
    (
        "Method Lifecycle",
        "Start a new method as Proposed, move it to Testing while you try it out, and mark it Adopted once it earns its place—or Rejected / Retired if it doesn't fit. You can reopen any retired method later without losing your past trial notes.",
    ),
];

pub fn render_help(
    ui: &mut egui::Ui,
    accent: RgbColor,
    tokens: ThemeTokens,
    on_restart_onboarding: &mut bool,
) {
    let _ = accent;
    page_header(
        ui,
        "Help & Learning Centre",
        "Core concepts, definitions, and how Personal OS fits together.",
        tokens,
        |ui| {
            if secondary_button(ui, "Restart onboarding guide", tokens).clicked() {
                *on_restart_onboarding = true;
            }
        },
    );

    ui.label(Typography::section_heading("Core Definitions", tokens));
    ui.add_space(Spacing::SM);

    for (term, def) in GLOSSARY {
        section_panel(ui, tokens, |ui| {
            ui.label(Typography::card_title(*term, tokens));
            ui.add_space(2.0);
            ui.label(Typography::muted(*def, tokens));
        });
        ui.add_space(Spacing::SM);
    }

    ui.add_space(Spacing::MD);
    ui.label(Typography::section_heading(
        "Working with Key Fields",
        tokens,
    ));
    ui.add_space(Spacing::SM);

    for (topic, guide) in FIELD_GUIDES {
        section_panel(ui, tokens, |ui| {
            ui.label(Typography::card_title(*topic, tokens));
            ui.add_space(2.0);
            ui.label(Typography::muted(*guide, tokens));
        });
        ui.add_space(Spacing::SM);
    }
}
