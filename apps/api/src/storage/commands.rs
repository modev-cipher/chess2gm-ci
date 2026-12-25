use super::{
    DraftTarget, Repository, SAFE_REVISION, StorageError, check_context,
    exposures::{is_unseen, record_run_start},
    lock_active_principal, write_draft,
};
use chess2gm_contracts::{
    canonical::MAX_SNAPSHOT_BYTES,
    exercise::{PromptOption, ReviewPolicy},
    views::{RunContext, RunPurpose, RunStartView},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Postgres, Transaction, types::Json};

pub(crate) struct StartRun<'a> {
    pub command_key: &'a str,
    pub position_id: &'a str,
    pub exercise_version_id: Option<&'a str>,
    pub mode: &'a str,
    pub drill: &'a str,
    pub linked_run_id: Option<&'a str>,
    pub purpose: RunPurpose,
    pub force_next_move_immediate: bool,
}

pub(crate) struct SaveDraft<'a> {
    pub command_key: &'a str,
    pub draft_id: Option<&'a str>,
    pub expected_revision: i64,
    pub snapshot: &'a str,
}

impl Repository {
    pub(crate) async fn start_run(
        &self,
        principal: &str,
        input: StartRun<'_>,
    ) -> Result<Value, StorageError> {
        let mut fields = vec![
            json!(input.position_id),
            json!(input.exercise_version_id),
            json!(input.mode),
            json!(input.drill),
            json!(input.linked_run_id),
        ];
        if input.purpose != RunPurpose::Practice {
            fields.push(json!(input.purpose));
        }
        let digest = command_digest(Value::Array(fields))?;
        with_entitled_receipt(
            self.pool(),
            principal,
            "START_RUN",
            input.command_key,
            &digest,
            async |connection| create_run(connection, principal, &input).await,
        )
        .await
    }

    pub(crate) async fn save_draft_command(
        &self,
        principal: &str,
        run_id: &str,
        input: SaveDraft<'_>,
    ) -> Result<Value, StorageError> {
        if input.snapshot.len() > MAX_SNAPSHOT_BYTES {
            return Err(StorageError::Invalid("INPUT_LIMIT"));
        }
        if !(0..SAFE_REVISION).contains(&input.expected_revision) {
            return Err(StorageError::Invalid("INVALID_DRAFT"));
        }
        let validated = self.validate_draft(input.snapshot).await?;
        let digest = command_digest(json!([
            run_id,
            input.draft_id,
            input.expected_revision,
            validated.canonical.digest
        ]))?;
        with_receipt(self.pool(), principal, "SAVE_DRAFT", input.command_key, &digest, async |connection| {
            let run = sqlx::query(
                "SELECT r.mode::text,r.drill,r.position_id::text,p.root_fen,p.history
                 FROM c2gm.runs r JOIN c2gm.positions p USING(position_id)
                 WHERE r.run_id=$1 AND r.principal_id=$2 FOR UPDATE OF r",
            ).bind(run_id).bind(principal).fetch_optional(&mut **connection).await?.ok_or(StorageError::NotFound)?;
            let resolved: bool = sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$1)")
                .bind(run_id).fetch_one(&mut **connection).await?;
            if resolved {
                return Err(StorageError::Conflict);
            }
            if validated.tree.run_id != run_id {
                return Err(StorageError::Invalid("RUN_CONTEXT_MISMATCH"));
            }
            check_context(connection, &run, &validated.tree).await?;
            let target = input.draft_id.map_or(DraftTarget::New, DraftTarget::Existing);
            let result = write_draft(connection, target, input.expected_revision, &validated).await?;
            Ok(json!({"draftId":result.draft_id,"revision":result.revision,"forked":result.forked}))
        }).await
    }

    pub(crate) async fn read_run(
        &self,
        principal: &str,
        run_id: &str,
    ) -> Result<Value, StorageError> {
        let mut connection = self.pool().acquire().await?;
        let owned: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT FROM c2gm.runs r
               JOIN c2gm.principals viewer ON viewer.principal_id=$2
               JOIN c2gm.principals owner ON owner.principal_id=r.principal_id
               WHERE r.run_id=$1
                 AND r.principal_id IN (SELECT c2gm.principal_scope($2))
                 AND viewer.erased_at IS NULL
                 AND (viewer.expires_at IS NULL OR viewer.expires_at>clock_timestamp())
                 AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=viewer.principal_id)
                 AND owner.erased_at IS NULL
                 AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=owner.principal_id)
             )",
        )
        .bind(run_id)
        .bind(principal)
        .fetch_one(&mut *connection)
        .await?;
        if !owned {
            return Err(StorageError::NotFound);
        }
        serde_json::to_value(run_start_view(&mut connection, run_id).await?)
            .map_err(|_| StorageError::Invalid("INVALID_RUN_VIEW"))
    }

    pub(crate) async fn list_open_runs(&self, principal: &str) -> Result<Value, StorageError> {
        let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT r.run_id::text, r.mode::text, r.drill, r.state,
                    to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             FROM c2gm.runs r
             JOIN c2gm.principals viewer ON viewer.principal_id=$1
             JOIN c2gm.principals owner ON owner.principal_id=r.principal_id
             WHERE r.principal_id IN (SELECT c2gm.principal_scope($1))
               AND viewer.erased_at IS NULL
               AND (viewer.expires_at IS NULL OR viewer.expires_at>clock_timestamp())
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=viewer.principal_id)
               AND owner.erased_at IS NULL
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=owner.principal_id)
               AND r.block_id IS NULL
               AND r.state NOT IN ('RESOLVED','SKIPPED')
               AND NOT EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id=r.run_id)
             ORDER BY r.created_at DESC, r.run_id DESC
             LIMIT 10",
        )
        .bind(principal)
        .fetch_all(self.pool())
        .await?;
        let runs: Vec<Value> = rows
            .into_iter()
            .map(|(run_id, mode, drill, state, started_at)| {
                json!({"runId": run_id, "mode": mode, "drill": drill, "state": state, "startedAt": started_at})
            })
            .collect();
        Ok(json!({ "runs": runs }))
    }

    pub(crate) async fn load_draft(
        &self,
        principal: &str,
        run_id: &str,
    ) -> Result<Value, StorageError> {
        let (draft_id, revision, snapshot, conflicts): (String, i64, Value, Value) = sqlx::query_as(
            "SELECT latest.draft_id::text,latest.revision,latest.snapshot,
                COALESCE((SELECT jsonb_agg(jsonb_build_object('draftId',d.draft_id,'revision',d.revision)
                                           ORDER BY d.updated_at DESC,d.draft_id)
                          FROM c2gm.drafts d WHERE d.run_id=r.run_id AND d.draft_id<>latest.draft_id
                          AND (d.conflict_of IS NOT NULL OR EXISTS(SELECT FROM c2gm.drafts f
                               WHERE f.run_id=d.run_id AND f.conflict_of=d.draft_id))), '[]'::jsonb)
             FROM c2gm.runs r JOIN c2gm.principals p USING(principal_id)
             JOIN LATERAL (SELECT draft_id,revision,snapshot FROM c2gm.drafts
                           WHERE run_id=r.run_id ORDER BY updated_at DESC,draft_id LIMIT 1) latest ON true
             WHERE r.run_id=$1 AND r.principal_id=$2 AND p.erased_at IS NULL
               AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp())
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
        ).bind(run_id).bind(principal).fetch_optional(self.pool()).await?.ok_or(StorageError::NotFound)?;
        Ok(
            json!({"draftId":draft_id,"revision":revision,"snapshot":snapshot.to_string(),"conflicts":conflicts}),
        )
    }
}

pub(crate) fn command_digest(request: Value) -> Result<String, StorageError> {
    let bytes =
        serde_json::to_vec(&request).map_err(|_| StorageError::Invalid("INVALID_REQUEST"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(crate) async fn check_receipt(
    connection: &mut PgConnection,
    principal: &str,
    operation: &str,
    command_key: &str,
    digest: &str,
) -> Result<Option<Value>, StorageError> {
    let receipt: Option<(String, Value)> = sqlx::query_as(
        "SELECT request_sha256::text,result FROM c2gm.command_receipts
         WHERE principal_id=$1 AND operation=$2 AND command_key=$3",
    )
    .bind(principal)
    .bind(operation)
    .bind(command_key)
    .fetch_optional(connection)
    .await?;
    match receipt {
        Some((recorded_digest, result)) => {
            if recorded_digest != digest {
                Err(StorageError::Conflict)
            } else {
                Ok(Some(result))
            }
        }
        None => Ok(None),
    }
}

pub(crate) async fn store_receipt(
    connection: &mut PgConnection,
    principal: &str,
    operation: &str,
    command_key: &str,
    digest: &str,
    result: &Value,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO c2gm.command_receipts(principal_id,operation,command_key,request_sha256,result)
         VALUES($1,$2,$3,$4,$5)",
    )
    .bind(principal)
    .bind(operation)
    .bind(command_key)
    .bind(digest)
    .bind(result)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn lock_account_for_principal(
    connection: &mut PgConnection,
    principal: &str,
) -> Result<(), StorageError> {
    let has_accounts: bool =
        sqlx::query_scalar("SELECT pg_catalog.to_regclass('c2gm.accounts') IS NOT NULL")
            .fetch_one(&mut *connection)
            .await?;
    if !has_accounts {
        return Ok(());
    }
    crate::billing::entitlements::lock_principal_quota_scope(&mut *connection, principal).await?;
    let linked_erased: Option<bool> = sqlx::query_scalar(
        "SELECT a.erased_at IS NOT NULL
         FROM c2gm.account_principals ap
         JOIN c2gm.accounts a USING(account_id)
         WHERE ap.principal_id = $1
         FOR UPDATE OF a",
    )
    .bind(principal)
    .fetch_optional(&mut *connection)
    .await?;
    if matches!(linked_erased, Some(true)) {
        return Err(StorageError::NotFound);
    }
    Ok(())
}

async fn with_receipt_inner(
    pool: &PgPool,
    principal: &str,
    operation: &str,
    command_key: &str,
    digest: &str,
    lock_account_first: bool,
    effect: impl AsyncFnOnce(&mut Transaction<'_, Postgres>) -> Result<Value, StorageError>,
) -> Result<Value, StorageError> {
    let mut tx = pool.begin().await?;
    if lock_account_first {
        lock_account_for_principal(&mut tx, principal).await?;
    }
    lock_active_principal(&mut tx, principal).await?;
    let result = if let Some(cached) =
        check_receipt(&mut tx, principal, operation, command_key, digest).await?
    {
        cached
    } else {
        let result = effect(&mut tx).await?;
        store_receipt(&mut tx, principal, operation, command_key, digest, &result).await?;
        result
    };
    tx.commit().await?;
    Ok(result)
}

pub(crate) async fn with_receipt(
    pool: &PgPool,
    principal: &str,
    operation: &str,
    command_key: &str,
    digest: &str,
    effect: impl AsyncFnOnce(&mut Transaction<'_, Postgres>) -> Result<Value, StorageError>,
) -> Result<Value, StorageError> {
    with_receipt_inner(
        pool,
        principal,
        operation,
        command_key,
        digest,
        false,
        effect,
    )
    .await
}

pub(crate) async fn with_entitled_receipt(
    pool: &PgPool,
    principal: &str,
    operation: &str,
    command_key: &str,
    digest: &str,
    effect: impl AsyncFnOnce(&mut Transaction<'_, Postgres>) -> Result<Value, StorageError>,
) -> Result<Value, StorageError> {
    with_receipt_inner(
        pool,
        principal,
        operation,
        command_key,
        digest,
        true,
        effect,
    )
    .await
}

pub(crate) async fn create_run(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    input: &StartRun<'_>,
) -> Result<Value, StorageError> {
    create_run_in_session(tx, principal, input, None).await
}

pub(crate) async fn create_run_in_session(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    input: &StartRun<'_>,
    session: Option<(&str, i32)>,
) -> Result<Value, StorageError> {
    if input.drill == "TIMED_MIXED_BLOCK" {
        return Err(StorageError::Invalid("TIMED_BLOCK_ROUTE_REQUIRED"));
    }
    if input.drill == "ASSISTED_EVAL_BAR" && input.mode == "STRICT_OTB" {
        return Err(StorageError::Invalid("MODE_DRILL_MISMATCH"));
    }
    let position_key: Option<String> = sqlx::query_scalar(
        "SELECT p.position_key FROM c2gm.positions p WHERE p.position_id=$1
         AND (p.owner_principal_id IS NULL OR p.owner_principal_id IN (SELECT c2gm.principal_scope($2)))
         AND p.rights_status IN ('SYNTHETIC','USABLE')
         AND NOT EXISTS(
           SELECT FROM c2gm.exercise_versions ev
           JOIN c2gm.items bi USING(item_id)
           WHERE ev.position_id=p.position_id AND bi.pool='BENCHMARK'
         )",
    )
    .bind(input.position_id)
    .bind(principal)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::NotFound)?;
    let mut inherited_exercise: Option<String> = None;
    let mut continues_mixed_presentation = false;
    if let Some(linked_run) = input.linked_run_id {
        let linked: Option<(Option<String>, Option<String>, String, bool)> = sqlx::query_as(
            "SELECT exercise_version_id::text, purpose, position_id::text,
                    COALESCE(drill='NEXT_MOVE' AND review_policy='IMMEDIATE',false)
             FROM c2gm.runs
             WHERE run_id=$1 AND principal_id=$2",
        )
        .bind(linked_run)
        .bind(principal)
        .fetch_optional(&mut **tx)
        .await?;
        let Some((linked_ex, linked_purpose, linked_pos, linked_as_mixed)) = linked else {
            return Err(StorageError::NotFound);
        };
        if linked_purpose.as_deref() == Some("BENCHMARK") {
            return Err(StorageError::ConflictWith("BENCHMARK_MODE_LOCKED"));
        }
        if input.exercise_version_id.is_none() && linked_pos == input.position_id {
            inherited_exercise = linked_ex;
            continues_mixed_presentation = linked_as_mixed && input.drill == "NEXT_MOVE";
        }
    }
    let effective_exercise_version_id = input.exercise_version_id.or(inherited_exercise.as_deref());
    let context = if let Some(exercise_version) = effective_exercise_version_id {
        let (validated, policy, drill, is_pro, truth_source_type): (
            bool,
            Option<Json<ReviewPolicy>>,
            Option<String>,
            bool,
            Option<String>,
        ) = sqlx::query_as(
            "SELECT e.status='VALIDATED',to_jsonb(e.default_review_policy),e.drill,
                    COALESCE(i.access_tier='PRO',false),e.truth_source_type
             FROM c2gm.exercise_versions e LEFT JOIN c2gm.items i USING(item_id)
             WHERE e.exercise_version_id=$1 AND e.position_id=$2
               AND (e.status='VALIDATED' OR e.item_id IS NOT NULL)
               AND (i.item_id IS NULL OR (i.pool='TRAINING' AND i.rights_tag IN ('SYNTHETIC','USABLE')
                    AND (i.owner_principal_id IS NULL OR i.owner_principal_id IN (SELECT c2gm.principal_scope($3)))))",
        )
        .bind(exercise_version)
        .bind(input.position_id)
        .bind(principal)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(StorageError::Invalid("INVALID_EXERCISE_VERSION"))?;
        if is_pro {
            crate::billing::entitlements::require_pro_in_tx(tx, principal).await?;
        }
        if input.force_next_move_immediate
            && (!matches!(input.purpose, RunPurpose::Practice | RunPurpose::Review)
                || input.drill != "NEXT_MOVE")
        {
            return Err(StorageError::Invalid("EXERCISE_DRILL_MISMATCH"));
        }
        let as_mixed = input.force_next_move_immediate || continues_mixed_presentation;
        if as_mixed {
            if !matches!(drill.as_deref(), Some("NEXT_MOVE" | "FIND_THE_WIN")) {
                return Err(StorageError::Invalid("EXERCISE_DRILL_MISMATCH"));
            }
        } else if drill.as_deref().is_some_and(|drill| drill != input.drill) {
            return Err(StorageError::Invalid("EXERCISE_DRILL_MISMATCH"));
        }
        if input.drill == "PLAY_OUT" && drill.is_none() {
            return Err(StorageError::Invalid("PLAY_OUT_EXERCISE_REQUIRED"));
        }
        let effective_policy = if as_mixed {
            ReviewPolicy::Immediate
        } else {
            policy.map_or(ReviewPolicy::Staged, |policy| policy.0)
        };
        let context = RunContext::for_exercise(input.purpose, effective_policy, validated);
        if truth_source_type.as_deref() == Some("PREPARED_LINE")
            && (context.effective_review_policy != ReviewPolicy::Immediate
                || input.drill != "NEXT_MOVE"
                || !matches!(context.purpose, RunPurpose::Practice | RunPurpose::Review))
        {
            return Err(StorageError::Invalid("EXERCISE_DRILL_MISMATCH"));
        }
        context
    } else {
        if input.force_next_move_immediate {
            return Err(StorageError::Invalid("EXERCISE_DRILL_MISMATCH"));
        }
        let is_pro_position: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT FROM c2gm.exercise_versions ev
               JOIN c2gm.items i USING(item_id)
               WHERE ev.position_id=$1
                 AND i.access_tier='PRO'
             )",
        )
        .bind(input.position_id)
        .fetch_one(&mut **tx)
        .await?;
        if is_pro_position {
            crate::billing::entitlements::require_pro_in_tx(tx, principal).await?;
        }
        if input.drill == "PLAY_OUT" {
            return Err(StorageError::Invalid("PLAY_OUT_EXERCISE_REQUIRED"));
        }
        let purpose = if session.is_some() {
            input.purpose
        } else {
            RunPurpose::Practice
        };
        RunContext::for_exercise(purpose, ReviewPolicy::Staged, false)
    };
    let first_exposure = match position_key.as_deref() {
        Some(key) => is_unseen(tx, principal, Some(key)).await?,
        None => {
            sqlx::query_scalar(
                "SELECT NOT EXISTS(SELECT FROM c2gm.runs WHERE position_id=$1
                  AND principal_id IN (SELECT c2gm.principal_scope($2)))",
            )
            .bind(input.position_id)
            .bind(principal)
            .fetch_one(&mut **tx)
            .await?
        }
    };
    let is_personal_source: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.position_sources WHERE position_id=$1)")
            .bind(input.position_id)
            .fetch_one(&mut **tx)
            .await?;
    let origin = if is_personal_source {
        "RETROSPECTIVE"
    } else if first_exposure {
        "FIRST_EXPOSURE"
    } else {
        "REPEAT_EXPOSURE"
    };
    let insert_result: Result<String, sqlx::Error> = match session {
        Some((session_id, session_ordinal)) => sqlx::query_scalar(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,
                     analysis_origin,linked_run_id,purpose,review_policy,counts_toward_mastery,
                     session_id,session_ordinal)
                 VALUES(gen_random_uuid()::text,$1,$2,$3,$4::c2gm.mode,$5,$6,$7,
                        ($8::jsonb)#>>'{}',($9::jsonb)#>>'{}',$10,$11,$12)
                 RETURNING run_id::text",
        )
        .bind(principal)
        .bind(input.position_id)
        .bind(effective_exercise_version_id)
        .bind(input.mode)
        .bind(input.drill)
        .bind(origin)
        .bind(input.linked_run_id)
        .bind(Json(context.purpose))
        .bind(Json(context.effective_review_policy))
        .bind(context.counts_toward_mastery)
        .bind(session_id)
        .bind(session_ordinal)
        .fetch_one(&mut **tx)
        .await,
        None => sqlx::query_scalar(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,
                     analysis_origin,linked_run_id,purpose,review_policy,counts_toward_mastery)
                 VALUES(gen_random_uuid()::text,$1,$2,$3,$4::c2gm.mode,$5,$6,$7,
                        ($8::jsonb)#>>'{}',($9::jsonb)#>>'{}',$10)
                 RETURNING run_id::text",
        )
        .bind(principal)
        .bind(input.position_id)
        .bind(effective_exercise_version_id)
        .bind(input.mode)
        .bind(input.drill)
        .bind(origin)
        .bind(input.linked_run_id)
        .bind(Json(context.purpose))
        .bind(Json(context.effective_review_policy))
        .bind(context.counts_toward_mastery)
        .fetch_one(&mut **tx)
        .await,
    };
    let run_id: String = insert_result.map_err(|error| match &error {
        sqlx::Error::Database(db)
            if db.code().as_deref() == Some("23514")
                && db.constraint() == Some("run_current_version") =>
        {
            StorageError::ItemVersionNotCurrent
        }
        _ => StorageError::Database(error),
    })?;
    if position_key.is_some() {
        record_run_start(tx, &run_id).await?;
    }
    serde_json::to_value(run_start_view(tx, &run_id).await?)
        .map_err(|_| StorageError::Invalid("INVALID_RUN_VIEW"))
}

/// Reports a review as practice: knowing a position was seen before is a hint until it is answered.
pub async fn run_start_view(
    connection: &mut PgConnection,
    run_id: &str,
) -> Result<RunStartView, StorageError> {
    let Json(mut view): Json<RunStartView> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
            'runId',r.run_id,'mode',r.mode,'drill',r.drill,
            'position',jsonb_build_object('positionId',p.position_id,'rootFen',p.root_fen,'history',p.history),
            'runContext',jsonb_build_object('purpose',COALESCE(NULLIF(r.purpose,'REVIEW'),'PRACTICE'),
                'effectiveReviewPolicy',COALESCE(r.review_policy,'STAGED'),
                'countsTowardMastery',COALESCE(r.counts_toward_mastery,false)),
            'exercise',CASE WHEN e.exercise_version_id IS NOT NULL THEN jsonb_build_object(
                'interaction',COALESCE(e.interaction,'SINGLE'),
                'answerKind',CASE WHEN e.truth_source_type='PREPARED_LINE' THEN 'ONE_PLY' ELSE COALESCE(e.answer_kind,'TREE') END,
                'prompt',e.prompt
            ) END
         ) FROM c2gm.runs r JOIN c2gm.positions p USING(position_id)
         LEFT JOIN c2gm.exercise_versions e USING(exercise_version_id) WHERE r.run_id=$1",
    ).bind(run_id).fetch_optional(connection).await?.ok_or(StorageError::NotFound)?;
    if let Some(prompt) = view
        .exercise
        .as_mut()
        .and_then(|exercise| exercise.prompt.as_mut())
    {
        prompt.validate().map_err(StorageError::Invalid)?;
        order_options(run_id, &mut prompt.reasons);
        if let Some(closed) = &mut prompt.closed_answer {
            order_options(run_id, &mut closed.options);
        }
    }
    Ok(view)
}

fn order_options(run_id: &str, entries: &mut [PromptOption]) {
    entries.sort_by_cached_key(|entry| {
        let mut hash = Sha256::new();
        hash.update(b"chess2gm.prompt-order.v1\n");
        hash.update(run_id.as_bytes());
        hash.update(b"\n");
        hash.update(entry.id.as_bytes());
        <[u8; 32]>::from(hash.finalize())
    });
}
