use super::*;

#[cfg(unix)]
#[test]
fn write_private_restricts_new_and_existing_files() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("synchaven-fsutil-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;

    let new = dir.join("new");
    write_private(&new, b"secret").unwrap();
    assert_eq!(mode(&new), 0o600);
    assert_eq!(std::fs::read(&new).unwrap(), b"secret");

    // A left-over file with wider permissions is tightened and overwritten
    let old = dir.join("old");
    std::fs::write(&old, b"previous, longer contents").unwrap();
    std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o644)).unwrap();
    write_private(&old, b"new").unwrap();
    assert_eq!(mode(&old), 0o600);
    assert_eq!(std::fs::read(&old).unwrap(), b"new");

    std::fs::remove_dir_all(&dir).unwrap();
}

/// The database holds password hashes: neither it nor its write-ahead log may be readable for other users.
#[cfg(unix)]
#[tokio::test]
async fn database_files_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("synchaven-fsutil-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("synchaven.db");
    let check = |when: &str| {
        for suffix in ["", "-wal", "-shm"] {
            let mode = std::fs::metadata(dir.join(format!("synchaven.db{suffix}"))).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{when}: {suffix}");
        }
    };
    let db = crate::db::open_for_server(&path).await.unwrap();
    check("new");
    db.close().await;
    // As older versions created it
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let _db = crate::db::open_for_server(&path).await.unwrap();
    check("existing");
    std::fs::remove_dir_all(&dir).unwrap();
}
