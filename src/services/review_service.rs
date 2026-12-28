use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::progression::{XP_REVIEW_CREATED, XpEventDraft};
use crate::domain::review::{Review, ReviewDraft, validate_review_draft};
use crate::errors::AppError;
use crate::infrastructure::clock::Clock;
use crate::services::progression_service;
use crate::storage::repositories::{competency_repo, review_repo};
use rusqlite::Connection;

pub fn create_review(
    connection: &Connection,
    draft: ReviewDraft,
    clock: &dyn Clock,
) -> Result<Review, AppError> {
    let validated = validate_review_draft(&draft)?;
    let now = clock.now_ms();
    let review = Review {
        id: new_entity_id(),
        title: validated.title,
        review_type: validated.review_type,
        review_date: validated.review_date,
        body_md: validated.body_md,
        created_at_ms: now,
        updated_at_ms: now,
    };
    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    review_repo::insert(&tx, &review)?;
    progression_service::award_once(
        &tx,
        XpEventDraft {
            event_type: "review_created".to_owned(),
            points: XP_REVIEW_CREATED,
            source_type: "review".to_owned(),
            source_id: review.id.to_string(),
            description: "Review created".to_owned(),
        },
        clock,
    )?;
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(review)
}
pub fn update_review(
    connection: &Connection,
    id: EntityId,
    draft: ReviewDraft,
    clock: &dyn Clock,
) -> Result<Review, AppError> {
    let existing = get_review(connection, id)?;
    let validated = validate_review_draft(&draft)?;
    let review = Review {
        id,
        title: validated.title,
        review_type: validated.review_type,
        review_date: validated.review_date,
        body_md: validated.body_md,
        created_at_ms: existing.created_at_ms,
        updated_at_ms: clock.now_ms(),
    };
    review_repo::update(connection, &review)?;
    Ok(review)
}
pub fn get_review(connection: &Connection, id: EntityId) -> Result<Review, AppError> {
    review_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "review",
        id: id.to_string(),
    })
}
pub fn list_reviews(connection: &Connection) -> Result<Vec<Review>, AppError> {
    review_repo::list(connection)
}

pub fn list_reviews_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<Review>, AppError> {
    review_repo::list_for_competency(connection, competency_id)
}
pub fn link_competency(
    connection: &Connection,
    review_id: EntityId,
    competency_id: EntityId,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    get_review(connection, review_id)?;
    competency_repo::find_by_id(connection, competency_id)?.ok_or(AppError::NotFound {
        entity: "competency",
        id: competency_id.to_string(),
    })?;
    review_repo::link_competency(connection, review_id, competency_id, clock.now_ms())
}

pub fn unlink_competency(
    connection: &Connection,
    review_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    get_review(connection, review_id)?;
    review_repo::unlink_competency(connection, review_id, competency_id)
}

pub fn list_competency_ids(
    connection: &Connection,
    review_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    get_review(connection, review_id)?;
    review_repo::list_competency_ids(connection, review_id)
}
