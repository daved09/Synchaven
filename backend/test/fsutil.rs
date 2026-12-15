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
