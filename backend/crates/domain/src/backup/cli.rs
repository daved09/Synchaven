//! `synchaven export` and `synchaven import`: the backup on the command line, e.g. before an update.

use std::{io::Write, path::Path};

use anyhow::{bail, Context};
use sqlx::SqlitePool;

use super::{export_db, import_db, parse};
use synchaven_core::crypto::SecretBox;

const USAGE: &str = "Usage:
  synchaven export [--passphrase-file PF] [FILE]              Export the database as JSON
                                                              (to standard output without FILE)
  synchaven import [--replace] [--passphrase-file PF] FILE    Import a JSON export (FILE \"-\" = standard input)

The export contains all password hashes and two-factor secrets. With a passphrase – from the file PF or the
environment variable EXPORT_PASSPHRASE, at least 12 characters – it is encrypted (Argon2id + AES-256-GCM);
the import of such a file needs the same passphrase.

The database is located at $DATA_DIR/synchaven.db. The import creates it if needed and brings it up
to the current schema. It refuses a database that already contains data – unless --replace is given,
which deletes all existing data first. The server must not be running during the import.";

/// Environment variable with the passphrase for `export`/`import` (instead of `--passphrase-file`)
const PASSPHRASE_ENV: &str = "EXPORT_PASSPHRASE";

/// Passphrase from `--passphrase-file` or `EXPORT_PASSPHRASE`; `None` if neither is given.
fn cli_passphrase(file: Option<&str>) -> anyhow::Result<Option<String>> {
    if let Some(file) = file {
        let text = std::fs::read_to_string(file).with_context(|| format!("Cannot read {file}"))?;
        // A trailing line break from an editor or `echo` is not part of the passphrase
        return Ok(Some(text.trim_end_matches(['\n', '\r']).to_string()));
    }
    Ok(std::env::var(PASSPHRASE_ENV).ok().filter(|p| !p.is_empty()))
}

/// Runs `export`/`import`. `None` if `cmd` is neither of these commands. `app_version` is recorded in exports.
pub async fn run_cli(cmd: &str, args: &[String], app_version: &str) -> Option<anyhow::Result<()>> {
    match cmd {
        "export" => Some(export_cli(args, app_version).await),
        "import" => Some(import_cli(args).await),
        _ => None,
    }
}

async fn open(create: bool) -> anyhow::Result<SqlitePool> {
    let path = synchaven_core::config::data_dir_from_env().join("synchaven.db");
    if !create && !path.is_file() {
        bail!("No database found at {} (check DATA_DIR)", path.display());
    }
    if create {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("Cannot create {}", dir.display()))?;
        }
    }
    synchaven_core::db::open_for_cli(&path, create).await
}

/// Writes a file only the owner can read: the export contains password hashes and the two-factor secrets in plaintext.
fn write_private(path: &str, data: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // `mode` only applies to new files – a left-over one would otherwise keep its permissions
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(data)?;
    file.sync_all()
}

async fn export_cli(args: &[String], app_version: &str) -> anyhow::Result<()> {
    let mut passphrase_file = None;
    let mut target = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--passphrase-file" => {
                passphrase_file = Some(it.next().map(String::as_str).ok_or_else(|| anyhow::anyhow!("{USAGE}"))?)
            }
            "-" if target.is_none() => target = Some(None),
            _ if target.is_none() => target = Some(Some(arg.as_str())),
            _ => bail!("{USAGE}"),
        }
    }
    let target = target.flatten();
    let passphrase = cli_passphrase(passphrase_file)?;
    if let Some(p) = &passphrase {
        synchaven_core::export_crypto::check_passphrase(p).map_err(anyhow::Error::msg)?;
    }
    let db = open(false).await?;
    let secrets = SecretBox::load(&synchaven_core::config::data_dir_from_env())?;
    let (export, summary) = export_db(&db, secrets.as_ref(), app_version).await?;
    db.close().await;

    let mut json = serde_json::to_vec_pretty(&export)?;
    if let Some(p) = &passphrase {
        json = synchaven_core::export_crypto::encrypt(&json, p)?;
        eprintln!("Export encrypted with the passphrase");
    } else {
        eprintln!(
            "Note: the export is not encrypted and contains all password hashes and two-factor secrets – \
             use --passphrase-file or {PASSPHRASE_ENV} to encrypt it"
        );
    }
    match target {
        Some(file) => {
            // Write to a temporary file first, so an abort doesn't leave a half-written export behind
            let tmp = format!("{file}.tmp");
            write_private(&tmp, &json).with_context(|| format!("Cannot write {tmp}"))?;
            std::fs::rename(&tmp, file).with_context(|| format!("Cannot write {file}"))?;
            eprintln!("Export written to {file} ({})", summary.join(", "));
        }
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(&json)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
            eprintln!("Export finished ({})", summary.join(", "));
        }
    }
    Ok(())
}

async fn import_cli(args: &[String]) -> anyhow::Result<()> {
    let mut replace = false;
    let mut passphrase_file = None;
    let mut file = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--replace" => replace = true,
            "--passphrase-file" => {
                passphrase_file = Some(it.next().map(String::as_str).ok_or_else(|| anyhow::anyhow!("{USAGE}"))?)
            }
            _ if file.is_none() => file = Some(arg.as_str()),
            _ => bail!("{USAGE}"),
        }
    }
    let Some(file) = file else { bail!("{USAGE}") };

    let json = if file == "-" {
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut buf)?;
        buf
    } else {
        std::fs::read(Path::new(file)).with_context(|| format!("Cannot read {file}"))?
    };
    let json = if synchaven_core::export_crypto::is_encrypted(&json) {
        let Some(p) = cli_passphrase(passphrase_file)? else {
            bail!("The export is encrypted – give its passphrase with --passphrase-file or {PASSPHRASE_ENV}")
        };
        synchaven_core::export_crypto::decrypt(&json, &p)?
    } else {
        json
    };
    let export = parse(&json)?;
    eprintln!(
        "Importing export from Synchaven {} of {} (migration {})",
        export.app_version,
        export.exported_at,
        export.migration.map_or("?".into(), |m| m.to_string())
    );

    let db = open(true).await?;
    synchaven_core::db::MIGRATOR.run(&db).await.context(
        "Migration failed – for the import, move the existing database aside \
         (rename synchaven.db, synchaven.db-wal, synchaven.db-shm), then a new one is created",
    )?;
    let report = import_db(&db, &export, replace).await?;
    for w in &report.warnings {
        eprintln!("Warning: {w}");
    }
    eprintln!("Import finished ({})", report.summary.join(", "));
    Ok(())
}
