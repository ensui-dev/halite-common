//! Backups and restore against a real PostgreSQL.

use halite_db::backup::{self, Spec};
use halite_db::testing::TestDb;

async fn rows(db: &TestDb) -> Vec<String> {
    sqlx::query_as::<_, (String,)>("SELECT name FROM things ORDER BY name")
        .fetch_all(&db.pool)
        .await
        .unwrap()
        .into_iter()
        .map(|(n,)| n)
        .collect()
}

#[tokio::test]
async fn a_backup_restores_the_database_and_files_and_keeps_what_it_replaced() {
    let db = TestDb::new().await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("secret.key"), b"key one").unwrap();
    std::fs::create_dir_all(data.join("ca")).unwrap();
    std::fs::write(data.join("ca/ca.key"), b"ca one").unwrap();
    sqlx::raw_sql("CREATE TABLE things (name TEXT PRIMARY KEY); INSERT INTO things VALUES ('a'), ('b');")
        .execute(&db.pool)
        .await
        .unwrap();
    let url = db.url();
    let spec = Spec {
        app: "halite-x",
        version: "1.0.0",
        database_url: &url,
        data_dir: &data,
        files: &["secret.key", "ca/ca.key"],
        protection: None,
    };
    let into = dir.path().join("backups");
    let first = backup::create(&spec, &into, 2).unwrap();
    backup::verify(&spec, &first).unwrap();

    // Changes after the backup, including a table a newer migration would add.
    sqlx::raw_sql("INSERT INTO things VALUES ('c'); CREATE TABLE added_later (x BIGINT);")
        .execute(&db.pool)
        .await
        .unwrap();
    std::fs::write(data.join("secret.key"), b"key two").unwrap();
    std::fs::write(data.join("ca/ca.key"), b"ca two").unwrap();

    {
        let _running = halite_db::lock::lock(&data, "halite-x").unwrap();
        let err = backup::restore(&spec, &first).unwrap_err();
        assert!(err.to_string().contains("halite-x is running"), "{err}");
    }
    halite_db::testing::wait_until_unlocked(&data, "halite-x");
    let aside = backup::restore(&spec, &first).unwrap().aside;
    assert_eq!(rows(&db).await, ["a", "b"]);
    assert!(
        sqlx::query("SELECT 1 FROM added_later").execute(&db.pool).await.is_err(),
        "later tables are gone"
    );
    assert_eq!(std::fs::read(data.join("secret.key")).unwrap(), b"key one");
    assert_eq!(std::fs::read(aside.join("secret.key")).unwrap(), b"key two");
    assert_eq!(std::fs::read(data.join("ca/ca.key")).unwrap(), b"ca one", "files in subdirectories too");
    assert_eq!(std::fs::read(aside.join("ca/ca.key")).unwrap(), b"ca two");
    assert!(aside.join("database.dump").is_file(), "the replaced database was dumped first");
    backup::verify(&spec, &aside).unwrap();
    backup::restore(&spec, &aside).unwrap();
    assert_eq!(rows(&db).await, ["a", "b", "c"], "going back is the same command");
    assert_eq!(std::fs::read(data.join("secret.key")).unwrap(), b"key two");

    // Damage is caught, and old SQLite backups are named for what they are.
    backup::create(&spec, &into, 2).unwrap();
    backup::create(&spec, &into, 2).unwrap();
    assert_eq!(backup::list(&into).unwrap().len(), 2, "older backups beyond keep are deleted");
    assert!(!first.exists());
    let third = backup::list(&into).unwrap().pop().unwrap();
    std::fs::write(third.join("secret.key"), b"tampered").unwrap();
    assert!(backup::verify(&spec, &third).unwrap_err().to_string().contains("checksum"));
    let old = dir.path().join("old");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("MANIFEST"), "halite-x-backup 1\n").unwrap();
    assert!(backup::verify(&spec, &old).unwrap_err().to_string().contains("migrate-from-sqlite"));
}

#[tokio::test]
async fn a_restore_never_follows_symlinks_in_the_data_directory() {
    let db = TestDb::new().await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(data.join("ca")).unwrap();
    std::fs::write(data.join("ca/ca.key"), b"ca").unwrap();
    let url = db.url();
    let spec = Spec {
        app: "halite-x",
        version: "1",
        database_url: &url,
        data_dir: &data,
        files: &["ca/ca.key"],
        protection: None,
    };
    let made = backup::create(&spec, &dir.path().join("b"), 3).unwrap();
    // The app (owning the directory) swaps ca/ for a link to somewhere else.
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::remove_dir_all(data.join("ca")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, data.join("ca")).unwrap();
    let err = backup::restore(&spec, &made).unwrap_err();
    assert!(err.to_string().contains("is a symlink"), "{err}");
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "nothing written through the link");
}
