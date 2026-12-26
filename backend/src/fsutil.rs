//! File system helpers.

use std::{io::Write, path::Path};

/// Writes a file only the owner can read (mode 0o600 on unix), e.g. for keys and secrets.
///
/// The file is created with restricted permissions right away, so its contents are never readable by others.
pub fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // `mode` only applies to new files – an existing one would otherwise keep wider permissions
    restrict(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

/// Makes an existing file accessible to its owner only (mode 0o600 on unix).
pub fn restrict(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
#[path = "../test/fsutil.rs"]
mod tests;
