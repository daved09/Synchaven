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
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(contents)?;
    file.sync_all()
}

#[cfg(test)]
#[path = "../test/fsutil.rs"]
mod tests;
