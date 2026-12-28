use rusqlite::Connection;

use crate::domain::assessment::{
    Assessment, AssessmentDraft, AssessmentKind, derive_displayed_level, validate_void_reason,
};
use crate::domain::competency::DisplayedCompetencyLevel;
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::progression::{XP_DEMONSTRATED_ASSESSMENT, XpEventDraft};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::services::progression_service;
use crate::storage::repositories::{assessment_repo, competency_repo, evidence_repo};

pub fn record_estimate(
    connection: &Connection,
    draft: AssessmentDraft,
    clock: &dyn Clock,
) -> Result<Assessment, AppError> {
    record(connection, draft, AssessmentKind::Estimate, clock)
}

pub fn record_demonstrated_assessment(
    connection: &Connection,
    draft: AssessmentDraft,
    clock: &dyn Clock,
) -> Result<Assessment, AppError> {
    record(connection, draft, AssessmentKind::Demonstrated, clock)
}

pub fn record_assessment_with_evidence(
    connection: &Connection,
    mut draft: AssessmentDraft,
    expected_kind: AssessmentKind,
    existing_evidence_ids: &[EntityId],
    new_evidence: Option<crate::domain::evidence::NewEvidence>,
    clock: &dyn Clock,
) -> Result<Assessment, AppError> {
    draft.kind = expected_kind;
    let competency = competency_repo::find_by_id(connection, draft.competency_id)?.ok_or(
        AppError::NotFound {
            entity: "competency",
            id: draft.competency_id.to_string(),
        },
    )?;
    draft.rubric_snapshot_json = competency.rubric_json.clone();
    let validated = draft.validate()?;
    if competency.is_archived() && !validated.confirm_archived_competency {
        return Err(ValidationError::Conflict {
            message: "This competency is archived. Confirm to record a historical assessment."
                .to_owned(),
        }
        .into());
    }
    let validated_evidence = new_evidence
        .as_ref()
        .map(|ev| crate::domain::evidence::validate_evidence(&ev.into()))
        .transpose()?;

    let now = clock.now_ms();
    let assessment = Assessment {
        id: new_entity_id(),
        competency_id: validated.competency_id,
        kind: validated.kind,
        assessment_type: validated.assessment_type,
        assessed_at_ms: validated.assessed_at_ms,
        level_awarded: validated.level_awarded,
        confidence: validated.confidence,
        summary: validated.summary,
        rubric_snapshot_json: validated.rubric_snapshot_json,
        is_voided: false,
        void_reason: None,
        voided_at_ms: None,
        created_at_ms: now,
    };

    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    assessment_repo::insert(&tx, &assessment)?;

    if let Some(ev) = validated_evidence {
        let evidence = crate::domain::evidence::Evidence {
            id: new_entity_id(),
            title: ev.title,
            evidence_type: ev.evidence_type,
            description: ev.description,
            text_content: ev.text_content,
            external_uri: ev.external_uri,
            local_file_path: ev.local_file_path,
            captured_at_ms: ev.captured_at_ms,
            created_at_ms: now,
            updated_at_ms: now,
        };
        evidence_repo::insert(&tx, &evidence)?;
        evidence_repo::link_assessment(&tx, assessment.id, evidence.id)?;
    }

    for &ev_id in existing_evidence_ids {
        evidence_repo::find_by_id(&tx, ev_id)?.ok_or(AppError::NotFound {
            entity: "evidence",
            id: ev_id.to_string(),
        })?;
        evidence_repo::link_assessment(&tx, assessment.id, ev_id)?;
    }

    if assessment.kind == AssessmentKind::Demonstrated {
        progression_service::award_once(
            &tx,
            XpEventDraft {
                event_type: "demonstrated_assessment_recorded".to_owned(),
                points: XP_DEMONSTRATED_ASSESSMENT,
                source_type: "assessment".to_owned(),
                source_id: assessment.id.to_string(),
                description: "Demonstrated assessment recorded".to_owned(),
            },
            clock,
        )?;
    }
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(assessment)
}

fn record(
    connection: &Connection,
    mut draft: AssessmentDraft,
    expected_kind: AssessmentKind,
    clock: &dyn Clock,
) -> Result<Assessment, AppError> {
    draft.kind = expected_kind;
    let competency = competency_repo::find_by_id(connection, draft.competency_id)?.ok_or(
        AppError::NotFound {
            entity: "competency",
            id: draft.competency_id.to_string(),
        },
    )?;
    // Snapshot is owned by the service to ensure the assessment captures the
    // rubric state at assessment time.
    draft.rubric_snapshot_json = competency.rubric_json.clone();
    let validated = draft.validate()?;
    if competency.is_archived() && !validated.confirm_archived_competency {
        return Err(ValidationError::Conflict {
            message: "This competency is archived. Confirm to record a historical assessment."
                .to_owned(),
        }
        .into());
    }
    let assessment = Assessment {
        id: new_entity_id(),
        competency_id: validated.competency_id,
        kind: validated.kind,
        assessment_type: validated.assessment_type,
        assessed_at_ms: validated.assessed_at_ms,
        level_awarded: validated.level_awarded,
        confidence: validated.confidence,
        summary: validated.summary,
        rubric_snapshot_json: validated.rubric_snapshot_json,
        is_voided: false,
        void_reason: None,
        voided_at_ms: None,
        created_at_ms: clock.now_ms(),
    };
    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    assessment_repo::insert(&tx, &assessment)?;
    if assessment.kind == AssessmentKind::Demonstrated {
        progression_service::award_once(
            &tx,
            XpEventDraft {
                event_type: "demonstrated_assessment_recorded".to_owned(),
                points: XP_DEMONSTRATED_ASSESSMENT,
                source_type: "assessment".to_owned(),
                source_id: assessment.id.to_string(),
                description: "Demonstrated assessment recorded".to_owned(),
            },
            clock,
        )?;
    }
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(assessment)
}

pub fn void_assessment(
    connection: &Connection,
    id: EntityId,
    reason: &str,
    clock: &dyn Clock,
) -> Result<Assessment, AppError> {
    let reason = validate_void_reason(reason)?;
    let mut assessment =
        assessment_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
            entity: "assessment",
            id: id.to_string(),
        })?;
    if assessment.is_voided {
        return Err(ValidationError::Conflict {
            message: "This assessment is already voided.".to_owned(),
        }
        .into());
    }
    let voided = assessment_repo::void_assessment(connection, id, &reason, clock.now_ms())?;
    if !voided {
        return Err(ValidationError::Conflict {
            message: "This assessment is already voided.".to_owned(),
        }
        .into());
    }
    assessment.is_voided = true;
    assessment.void_reason = Some(reason);
    assessment.voided_at_ms = Some(clock.now_ms());
    Ok(assessment)
}

pub fn get_current_level(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<DisplayedCompetencyLevel, AppError> {
    let inputs = assessment_repo::level_inputs_for_competency(connection, competency_id)?;
    Ok(derive_displayed_level(&inputs))
}

pub fn list_assessments(
    connection: &Connection,
    competency_id: EntityId,
    include_voided: bool,
) -> Result<Vec<Assessment>, AppError> {
    competency_repo::find_by_id(connection, competency_id)?.ok_or(AppError::NotFound {
        entity: "competency",
        id: competency_id.to_string(),
    })?;
    assessment_repo::list_for_competency(connection, competency_id, include_voided)
}

pub fn link_evidence(
    connection: &Connection,
    assessment_id: EntityId,
    evidence_id: EntityId,
) -> Result<(), AppError> {
    assessment_repo::find_by_id(connection, assessment_id)?.ok_or(AppError::NotFound {
        entity: "assessment",
        id: assessment_id.to_string(),
    })?;
    evidence_repo::find_by_id(connection, evidence_id)?.ok_or(AppError::NotFound {
        entity: "evidence",
        id: evidence_id.to_string(),
    })?;
    evidence_repo::link_assessment(connection, assessment_id, evidence_id)
}

pub fn unlink_evidence(
    connection: &Connection,
    assessment_id: EntityId,
    evidence_id: EntityId,
) -> Result<(), AppError> {
    evidence_repo::unlink_assessment(connection, assessment_id, evidence_id)
}

pub fn list_evidence_for_assessment(
    connection: &Connection,
    assessment_id: EntityId,
) -> Result<Vec<crate::domain::evidence::Evidence>, AppError> {
    assessment_repo::find_by_id(connection, assessment_id)?.ok_or(AppError::NotFound {
        entity: "assessment",
        id: assessment_id.to_string(),
    })?;
    evidence_repo::list_for_assessment(connection, assessment_id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeAssessmentActivity {
    NoActivity,
    EstimatesOnly {
        estimate_count: usize,
        latest_assessed_at_ms: i64,
    },
    Demonstrated {
        demonstrated_count: usize,
        estimate_count: usize,
        latest_assessed_at_ms: i64,
    },
}

pub fn attribute_assessment_activity(
    connection: &Connection,
    competency_ids: &[EntityId],
) -> Result<AttributeAssessmentActivity, AppError> {
    let mut demonstrated_count = 0usize;
    let mut estimate_count = 0usize;
    let mut latest_demonstrated: Option<i64> = None;
    let mut latest_estimate: Option<i64> = None;

    for &comp_id in competency_ids {
        for assessment in assessment_repo::list_for_competency(connection, comp_id, false)? {
            match assessment.kind {
                AssessmentKind::Demonstrated => {
                    demonstrated_count += 1;
                    latest_demonstrated =
                        Some(latest_demonstrated.map_or(assessment.assessed_at_ms, |m| {
                            m.max(assessment.assessed_at_ms)
                        }));
                }
                AssessmentKind::Estimate => {
                    estimate_count += 1;
                    latest_estimate =
                        Some(latest_estimate.map_or(assessment.assessed_at_ms, |m| {
                            m.max(assessment.assessed_at_ms)
                        }));
                }
            }
        }
    }

    if demonstrated_count > 0 {
        Ok(AttributeAssessmentActivity::Demonstrated {
            demonstrated_count,
            estimate_count,
            latest_assessed_at_ms: latest_demonstrated.unwrap_or(0),
        })
    } else if estimate_count > 0 {
        Ok(AttributeAssessmentActivity::EstimatesOnly {
            estimate_count,
            latest_assessed_at_ms: latest_estimate.unwrap_or(0),
        })
    } else {
        Ok(AttributeAssessmentActivity::NoActivity)
    }
}

pub fn list_all_assessments(
    connection: &Connection,
    include_voided: bool,
) -> Result<Vec<(String, Assessment)>, AppError> {
    let competencies = competency_repo::list(
        connection,
        &crate::domain::competency::CompetencyFilter {
            status: crate::domain::enums::StatusFilter::All,
            ..Default::default()
        },
        crate::domain::competency::CompetencySort::Name,
    )?;
    let mut all = Vec::new();
    for comp in competencies {
        for a in assessment_repo::list_for_competency(connection, comp.id, include_voided)? {
            all.push((comp.name.clone(), a));
        }
    }
    all.sort_by(|a, b| {
        b.1.assessed_at_ms
            .cmp(&a.1.assessed_at_ms)
            .then_with(|| b.1.created_at_ms.cmp(&a.1.created_at_ms))
    });
    Ok(all)
}
