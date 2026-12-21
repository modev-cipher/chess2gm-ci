use sqlx::{Postgres, Transaction};

use crate::{progression, storage::StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    TimedBlock,
    Benchmark,
}

impl BlockKind {
    const fn db_str(self) -> &'static str {
        match self {
            Self::TimedBlock => "TIMED_BLOCK",
            Self::Benchmark => "BENCHMARK",
        }
    }
}

/// Opens a server-owned deferred-review session block (`T-032-01`).
pub async fn open_session(
    tx: &mut Transaction<'_, Postgres>,
    block_id: &str,
    principal_id: &str,
    kind: BlockKind,
    duration_ms: Option<i64>,
) -> Result<(), StorageError> {
    if kind == BlockKind::TimedBlock && duration_ms.is_none_or(|ms| ms <= 0) {
        return Err(StorageError::Invalid("INVALID_TIMED_BLOCK_DURATION"));
    }
    if duration_ms.is_some_and(|ms| ms <= 0) {
        return Err(StorageError::Invalid("INVALID_TIMED_BLOCK_DURATION"));
    }

    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id, principal_id, duration_ms, kind)
         VALUES($1, $2, $3, $4)",
    )
    .bind(block_id)
    .bind(principal_id)
    .bind(duration_ms)
    .bind(kind.db_str())
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Closes a deferred-review session and publishes its deferred outcomes in the same transaction (`T-032-01`).
pub async fn close_session(
    tx: &mut Transaction<'_, Postgres>,
    block_id: &str,
    abandoned: bool,
) -> Result<(), StorageError> {
    let closed: Option<bool> = sqlx::query_scalar(
        "SELECT closed_at IS NOT NULL FROM c2gm.training_blocks WHERE block_id = $1 FOR UPDATE",
    )
    .bind(block_id)
    .fetch_optional(&mut **tx)
    .await?;

    match closed {
        None => return Err(StorageError::NotFound),
        Some(true) => return Err(StorageError::ConflictWith("BENCHMARK_ALREADY_CLOSED")),
        Some(false) => {}
    }

    sqlx::query(
        "UPDATE c2gm.training_blocks
         SET closed_at = clock_timestamp(), abandoned = $2
         WHERE block_id = $1",
    )
    .bind(block_id)
    .bind(abandoned)
    .execute(&mut **tx)
    .await?;

    progression::publish_block(tx, block_id).await?;
    Ok(())
}
