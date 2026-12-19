//! The error of all database functions.

use crate::error::AppError;

/// A failed database operation.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct DbError(#[from] sqlx::Error);

pub type DbResult<T> = Result<T, DbError>;

impl DbError {
    /// The error of a lookup that found no row (turns into [`AppError::NotFound`]).
    pub(crate) fn not_found() -> Self {
        Self(sqlx::Error::RowNotFound)
    }

    /// A `UNIQUE` constraint was violated.
    pub fn is_unique_violation(&self) -> bool {
        matches!(&self.0, sqlx::Error::Database(e) if e.is_unique_violation())
    }
}

impl From<DbError> for AppError {
    fn from(e: DbError) -> Self {
        match e.0 {
            sqlx::Error::RowNotFound => AppError::NotFound,
            other => AppError::Internal(other.into()),
        }
    }
}
