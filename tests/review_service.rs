mod common;
use common::{NOW_MS, TestDb};
use personal_os::domain::review::ReviewDraft;
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{progression_service, review_service};
use personal_os::storage::repositories::settings_repo;

fn draft() -> ReviewDraft {
    ReviewDraft {
        title: "Weekly".into(),
        review_type: "weekly".into(),
        review_date: "2026-01-01".into(),
        body_md: "notes".into(),
    }
}

#[test]
fn create_update_review_awards_xp_once() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let r = review_service::create_review(db.conn(), draft(), &clock).unwrap();
    assert_eq!(db.count("xp_events"), 1);
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 5);
    // update does not award XP
    let r2 = review_service::update_review(
        db.conn(),
        r.id,
        ReviewDraft {
            title: "Weekly 2".into(),
            ..draft()
        },
        &clock,
    )
    .unwrap();
    assert_eq!(r2.title, "Weekly 2");
    assert_eq!(r2.created_at_ms, r.created_at_ms);
    assert_eq!(db.count("xp_events"), 1);
}

#[test]
fn review_xp_respects_toggle_and_validation() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    settings_repo::load_or_create(db.conn(), NOW_MS).unwrap();
    db.conn()
        .execute("UPDATE app_settings SET xp_enabled = 0 WHERE id = 1", [])
        .unwrap();
    review_service::create_review(db.conn(), draft(), &clock).unwrap();
    assert_eq!(db.count("xp_events"), 0);
    assert!(
        review_service::create_review(
            db.conn(),
            ReviewDraft {
                title: " ".into(),
                ..draft()
            },
            &clock
        )
        .is_err()
    );
}
