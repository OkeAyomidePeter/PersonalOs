mod common;

use std::fs;

use common::TestDb;
use personal_os::domain::attribute::NewAttribute;
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::CompetencyStatus;
use personal_os::errors::{AppError, BackupError};
use personal_os::infrastructure::backup::restore::{
    create_local_encrypted_backup, restore_from_file,
};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{attribute_service, competency_service};
use personal_os::storage::connection::open_database;

#[test]
fn e2e_09_local_encrypted_backup_and_restore_protects_live_db() {
    let source = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    let attr = attribute_service::create_attribute(
        source.conn(),
        NewAttribute {
            name: "Engineering".to_owned(),
            description: Some("Core craft".to_owned()),
        },
        &clock,
    )
    .expect("attr");
    let comp = competency_service::create_competency(
        source.conn(),
        NewCompetency {
            name: "Rust Systems".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("comp");

    let backup_dir = source.dirs.backups_dir();
    let backup_path = backup_dir.join("test-backup.posbackup");
    let passphrase = "strong-test-passphrase";

    let info = create_local_encrypted_backup(&source.path(), &backup_path, passphrase)
        .expect("create encrypted backup");
    assert!(info.size_bytes > 72);

    let bytes = fs::read(&backup_path).expect("read backup");
    assert!(bytes.starts_with(b"POSBACKUP"));
    assert!(
        !bytes.windows(15).any(|w| w == b"SQLite format 3"),
        "encrypted backup must not contain raw SQLite header"
    );

    // Restore into a fresh target DB
    let mut target = TestDb::new();
    let target_live_attr = attribute_service::create_attribute(
        target.conn(),
        NewAttribute {
            name: "Existing Before Restore".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect("pre-existing attr");

    let safety_path = target.dirs.backups_dir().join("safety.posbackup");
    let restore_info = restore_from_file(
        &backup_path,
        passphrase,
        &target.path(),
        Some(&safety_path),
        common::NOW_MS + 1000,
    )
    .expect("restore");
    assert!(restore_info.safety_backup_path.is_some());
    assert!(safety_path.exists());

    target.reopen();
    let attrs =
        attribute_service::list_attributes(target.conn(), Default::default(), Default::default())
            .expect("list attrs");
    assert_eq!(attrs.len(), 1);
    assert_eq!(attrs[0].id, attr.id);
    assert_ne!(attrs[0].id, target_live_attr.id);

    let comps = competency_service::list_competencies(
        target.conn(),
        Default::default(),
        Default::default(),
    )
    .expect("list comps");
    assert_eq!(comps.len(), 1);
    assert_eq!(comps[0].id, comp.id);

    // Wrong passphrase leaves target DB untouched
    let wrong_err = restore_from_file(
        &backup_path,
        "wrong-passphrase",
        &target.path(),
        None,
        common::NOW_MS + 2000,
    )
    .expect_err("wrong passphrase");
    assert!(matches!(
        wrong_err,
        AppError::Backup(BackupError::AuthenticationFailed)
    ));
    let reopened = open_database(&target.path()).expect("reopen");
    let attrs_after =
        attribute_service::list_attributes(&reopened, Default::default(), Default::default())
            .expect("list");
    assert_eq!(attrs_after.len(), 1);
    assert_eq!(attrs_after[0].id, attr.id);

    // Corrupted ciphertext fails authentication and leaves target DB untouched
    let mut corrupted = bytes;
    let last = corrupted.len() - 1;
    corrupted[last] ^= 0x5A;
    let corrupt_path = backup_dir.join("corrupted.posbackup");
    fs::write(&corrupt_path, &corrupted).expect("write corrupt");

    let corrupt_err = restore_from_file(
        &corrupt_path,
        passphrase,
        &target.path(),
        None,
        common::NOW_MS + 3000,
    )
    .expect_err("corrupt backup");
    assert!(matches!(
        corrupt_err,
        AppError::Backup(BackupError::AuthenticationFailed)
    ));
}
