//! Architecture rules checked as tests.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Only `src/db/` talks to the database: nothing else in `src/` may name `sqlx`. The tests in `test/` are not
/// checked, they may set up and check data with their own SQL.
#[test]
fn only_the_db_module_uses_sqlx() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(files.len() > 50, "found only {} source files in {}", files.len(), src.display());

    let mut violations = Vec::new();
    for file in files.iter().filter(|f| !f.starts_with(src.join("db"))) {
        let text = std::fs::read_to_string(file).unwrap();
        for (n, line) in text.lines().enumerate() {
            if line.contains("sqlx") {
                violations.push(format!("{}:{}: {}", file.strip_prefix(&src).unwrap().display(), n + 1, line.trim()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "sqlx may only be used in src/db/ (add a function there instead):\n{}",
        violations.join("\n")
    );
}
