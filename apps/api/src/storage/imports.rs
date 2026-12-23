use chess2gm_contracts::game::GamePlatform;
use serde::Serialize;
use sqlx::types::Json;
use std::num::NonZeroU32;

use super::{Repository, StorageError};
use crate::import::{ImportCounts, platform_name, valid_username};

#[derive(sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportProgress {
    pub state: String,
    pub counts: Json<ImportCounts>,
    pub error_code: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActiveImportJob {
    pub import_id: String,
    pub platform: String,
    pub username: String,
    pub state: String,
    pub counts: Json<ImportCounts>,
    pub error_code: Option<String>,
}

impl Repository {
    pub fn with_import_max_games(mut self, limit: NonZeroU32) -> Self {
        self.import_max_games = limit;
        self
    }

    pub fn import_max_games(&self) -> u32 {
        self.import_max_games.get()
    }

    pub(crate) async fn start_import_for_principal(
        &self,
        principal: &str,
        command_key: &str,
        platform: GamePlatform,
        username: &str,
        requested_max_games: Option<u32>,
    ) -> Result<String, StorageError> {
        let platform =
            platform_name(platform).ok_or(StorageError::Invalid("IMPORT_PLATFORM_INVALID"))?;
        if !valid_username(username) {
            return Err(StorageError::Invalid("IMPORT_USERNAME_INVALID"));
        }
        let mut tx = self.pool.begin().await?;
        let max_games = crate::billing::entitlements::effective_import_limit_and_check_quota_in_tx(
            &mut tx,
            principal,
            command_key,
            requested_max_games,
            self.import_max_games(),
        )
        .await?;
        let username = username.to_ascii_lowercase();
        let requested_max = i64::from(max_games.max(1));

        let existing: Option<(String, String, String, i64)> = sqlx::query_as(
            "SELECT j.import_id::text,j.platform,j.username,j.max_games
             FROM c2gm.import_jobs j
             WHERE j.principal_id=$1 AND j.idempotency_key=$2
               AND j.principal_id IN (SELECT c2gm.principal_scope($1))",
        )
        .bind(principal)
        .bind(command_key)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((id, previous_platform, previous_username, previous_max_games)) = existing {
            if previous_platform == platform
                && previous_username.eq_ignore_ascii_case(&username)
                && previous_max_games == requested_max
            {
                tx.commit().await?;
                return Ok(id);
            }
            return Err(StorageError::Conflict);
        }

        let scope_active: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT FROM c2gm.import_jobs
               WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                 AND state IN ('QUEUED','RUNNING')
             )",
        )
        .bind(principal)
        .fetch_one(&mut *tx)
        .await?;
        if scope_active {
            return Err(StorageError::ImportActive);
        }

        let created: Option<String> = sqlx::query_scalar(
            "INSERT INTO c2gm.import_jobs(import_id,principal_id,platform,username,idempotency_key,state,max_games)
             VALUES (gen_random_uuid()::text,$1,$2,$3,$4,'QUEUED',$5)
             ON CONFLICT DO NOTHING RETURNING import_id::text",
        )
        .bind(principal)
        .bind(platform)
        .bind(&username)
        .bind(command_key)
        .bind(requested_max)
        .fetch_optional(&mut *tx)
        .await?;
        match created {
            Some(id) => {
                tx.commit().await?;
                Ok(id)
            }
            None => Err(StorageError::ImportActive),
        }
    }

    pub(crate) async fn active_import(
        &self,
        principal: &str,
    ) -> Result<Option<ActiveImportJob>, StorageError> {
        sqlx::query_as(
            "SELECT import_id::text, platform, username, state, counts, error_code
             FROM c2gm.import_jobs
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND state IN ('QUEUED', 'RUNNING')
             ORDER BY created_at DESC, import_id DESC
             LIMIT 1",
        )
        .bind(principal)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub(crate) async fn import_progress(
        &self,
        principal: &str,
        import_id: &str,
    ) -> Result<ImportProgress, StorageError> {
        sqlx::query_as(
            "SELECT state,counts,error_code FROM c2gm.import_jobs
             WHERE import_id=$2 AND principal_id IN (SELECT c2gm.principal_scope($1))",
        )
        .bind(principal)
        .bind(import_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(StorageError::NotFound)
    }

    pub(crate) async fn cancel_import(
        &self,
        principal: &str,
        import_id: &str,
    ) -> Result<String, StorageError> {
        let cancelled = sqlx::query_scalar(
            "UPDATE c2gm.import_jobs SET state='CANCELLED',lease_owner=NULL,lease_until=NULL
             WHERE import_id=$2 AND principal_id IN (SELECT c2gm.principal_scope($1))
               AND state IN ('QUEUED','RUNNING') RETURNING state",
        )
        .bind(principal)
        .bind(import_id)
        .fetch_optional(&self.pool)
        .await?;
        if let Some(state) = cancelled {
            return Ok(state);
        }
        Ok(self.import_progress(principal, import_id).await?.state)
    }
}
