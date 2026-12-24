use std::collections::{BTreeMap, BTreeSet};

use chess2gm_contracts::{
    ReplayRequest,
    training::{NodeLegality, TrainingSnapshot, mode_draws_lines},
};
use chess2gm_domain::{position_key, replay};
use sqlx::{PgConnection, Postgres, Transaction};

use super::StorageError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExposureSource {
    Lesson,
    Review,
    PlayOut,
    OwnLine,
}

pub struct ShownBoard<'a> {
    pub root_fen: &'a str,
    pub lines: &'a [Vec<String>],
}

pub async fn is_unseen(
    connection: &mut PgConnection,
    principal: &str,
    key: Option<&str>,
) -> Result<bool, StorageError> {
    let Some(key) = key else {
        return Ok(false);
    };
    Ok(sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT FROM c2gm.exposures
           WHERE principal_id IN (SELECT c2gm.principal_scope($1)) AND position_key=$2)",
    )
    .bind(principal)
    .bind(key)
    .fetch_one(connection)
    .await?)
}

pub(super) async fn record_run_start(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO c2gm.exposures(principal_id,position_key,source,run_id,purpose)
         SELECT r.principal_id,p.position_key,'RUN',r.run_id,r.purpose
         FROM c2gm.runs r JOIN c2gm.positions p USING(position_id)
         WHERE r.run_id=$1 AND p.position_key IS NOT NULL",
    )
    .bind(run_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn record_shown(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    boards: &[ShownBoard<'_>],
    source: ExposureSource,
) -> Result<u64, StorageError> {
    let mut keys = BTreeSet::new();
    for board in boards {
        keys.insert(key_for_fen(board.root_fen)?);
        for line in board.lines {
            let played = replay(&ReplayRequest {
                root_fen: board.root_fen.to_owned(),
                moves: line.clone(),
            })
            .map_err(|error| StorageError::Invalid(error.code()))?;
            for fen in played.legal_fens.iter().skip(1) {
                keys.insert(key_for_fen(fen)?);
            }
        }
    }
    if keys.is_empty() {
        return Ok(0);
    }
    let keys: Vec<_> = keys.into_iter().collect();
    let inserted = sqlx::query(
        "INSERT INTO c2gm.exposures(principal_id,position_key,source)
         SELECT $1,key,$3 FROM unnest($2::text[]) AS boards(key)
         ON CONFLICT (principal_id,position_key) WHERE source<>'RUN' DO NOTHING",
    )
    .bind(principal)
    .bind(keys)
    .bind(source)
    .execute(&mut **tx)
    .await?;
    Ok(inserted.rows_affected())
}

pub(super) async fn record_entered_lines(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    snapshot: &TrainingSnapshot,
    legality: &BTreeMap<String, NodeLegality>,
) -> Result<(), StorageError> {
    if mode_draws_lines(&snapshot.mode) {
        let boards: Vec<_> = legality
            .values()
            .filter_map(|node| node.strict_fen.as_deref())
            .map(|root_fen| ShownBoard {
                root_fen,
                lines: &[],
            })
            .collect();
        record_shown(tx, principal, &boards, ExposureSource::OwnLine).await?;
    }
    Ok(())
}

fn key_for_fen(fen: &str) -> Result<String, StorageError> {
    position_key(fen).map_err(|error| StorageError::Invalid(error.code()))
}
