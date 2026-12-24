use chess2gm_contracts::{
    PositionHistory, ReplayRequest,
    exercise::{
        AnswerKind, ExerciseDepth, ExerciseDrill, ExerciseInteraction, ExercisePool,
        ExercisePrompt, ExerciseSkill, ReviewForm, ReviewPolicy, TruthSourceType,
    },
    views::RunPurpose,
};
use chess2gm_domain::{position_key, replay};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    billing::entitlements::require_pro_in_tx,
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ItemDefinitionFile, ItemPositionSpec, ItemRightsTag, ItemSourceSpec},
        key::{KeyTruthDocument, TruthVerification},
    },
    identity::{random_hex, sha256_hex},
    repertoire::{
        RepertoireConfig,
        proposals::{dedup_candidates, parse_pgn_for_side},
    },
    settings,
    storage::{
        StorageError,
        commands::{StartRun, command_digest, create_run, with_entitled_receipt, with_receipt},
        exercises::ItemAccess,
        exposures::{ExposureSource, ShownBoard, record_shown},
        lock_active_principal,
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireMoveView {
    pub move_id: String,
    pub side: String,
    pub position_key: String,
    pub root_fen: String,
    pub move_uci: String,
    pub source: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepertoireProposal {
    pub side: String,
    pub position_key: String,
    pub root_fen: String,
    pub moves: Vec<String>,
}

fn valid_uci(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 4 || b.len() == 5)
        && [b[0], b[2]].iter().all(|c| (b'a'..=b'h').contains(c))
        && [b[1], b[3]].iter().all(|c| (b'1'..=b'8').contains(c))
        && (b.len() == 4 || b"qrbn".contains(&b[4]))
}

pub async fn list_repertoire(
    pool: &PgPool,
    principal_id: &str,
    side: Option<&str>,
) -> Result<Vec<RepertoireMoveView>, StorageError> {
    if let Some(s) = side
        && !matches!(s, "w" | "b")
    {
        return Err(StorageError::Invalid("INVALID_REPERTOIRE_SIDE"));
    }
    let mut conn = pool.acquire().await?;
    let rows = sqlx::query(
        "SELECT move_id::text, side, position_key, root_fen, move_uci, source,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at
         FROM c2gm.repertoire_moves
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND active = true
           AND ($2::text IS NULL OR side = $2)
         ORDER BY side ASC, position_key ASC, move_uci ASC",
    )
    .bind(principal_id)
    .bind(side)
    .fetch_all(&mut *conn)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| RepertoireMoveView {
            move_id: r.get("move_id"),
            side: r.get("side"),
            position_key: r.get("position_key"),
            root_fen: r.get("root_fen"),
            move_uci: r.get("move_uci"),
            source: r.get("source"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn put_repertoire_move(
    pool: &PgPool,
    principal_id: &str,
    side: &str,
    root_fen: &str,
    move_uci: &str,
) -> Result<RepertoireMoveView, StorageError> {
    if !matches!(side, "w" | "b") {
        return Err(StorageError::Invalid("INVALID_REPERTOIRE_SIDE"));
    }
    let pkey = position_key(root_fen).map_err(|e| StorageError::Invalid(e.code()))?;
    let fen_side = pkey.split_whitespace().nth(1).unwrap_or("");
    if fen_side != side {
        return Err(StorageError::Invalid("REPERTOIRE_SIDE_MISMATCH"));
    }
    if !valid_uci(move_uci) {
        return Err(StorageError::Invalid("ILLEGAL_MOVE"));
    }
    let rep = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: vec![move_uci.to_owned()],
    })
    .map_err(|e| StorageError::Invalid(e.code()))?;
    if rep.first_illegal_ply.is_some() || rep.legal_fens.len() != 2 {
        return Err(StorageError::Invalid("ILLEGAL_MOVE"));
    }

    let mut tx = pool.begin().await?;
    crate::billing::entitlements::lock_principal_quota_scope(&mut tx, principal_id).await?;

    if let Some(existing) = sqlx::query(
        "SELECT move_id::text, side, position_key, root_fen, move_uci, source,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at
         FROM c2gm.repertoire_moves
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND side = $2 AND position_key = $3 AND move_uci = $4 AND active = true
         ORDER BY created_at ASC, move_id ASC
         LIMIT 1",
    )
    .bind(principal_id)
    .bind(side)
    .bind(&pkey)
    .bind(move_uci)
    .fetch_optional(&mut *tx)
    .await?
    {
        tx.commit().await?;
        return Ok(RepertoireMoveView {
            move_id: existing.get("move_id"),
            side: existing.get("side"),
            position_key: existing.get("position_key"),
            root_fen: existing.get("root_fen"),
            move_uci: existing.get("move_uci"),
            source: existing.get("source"),
            created_at: existing.get("created_at"),
        });
    }

    let move_id = format!(
        "repmv-{}",
        random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let inserted = sqlx::query(
        "INSERT INTO c2gm.repertoire_moves(
           move_id, principal_id, side, position_key, root_fen, move_uci, source
         ) VALUES($1, $2, $3, $4, $5, $6, 'MANUAL')
         ON CONFLICT (principal_id, side, position_key, move_uci) WHERE active DO NOTHING
         RETURNING move_id::text, side, position_key, root_fen, move_uci, source,
                   to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at",
    )
    .bind(&move_id)
    .bind(principal_id)
    .bind(side)
    .bind(&pkey)
    .bind(root_fen)
    .bind(move_uci)
    .fetch_optional(&mut *tx)
    .await?;

    let row = match inserted {
        Some(row) => {
            let line = [vec![move_uci.to_owned()]];
            record_shown(
                &mut tx,
                principal_id,
                &[ShownBoard {
                    root_fen,
                    lines: &line,
                }],
                ExposureSource::OwnLine,
            )
            .await?;
            row
        }
        None => {
            sqlx::query(
                "SELECT move_id::text, side, position_key, root_fen, move_uci, source,
                        to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at
                 FROM c2gm.repertoire_moves
                 WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                   AND side = $2 AND position_key = $3 AND move_uci = $4 AND active = true
                 ORDER BY created_at ASC, move_id ASC
                 LIMIT 1",
            )
            .bind(principal_id)
            .bind(side)
            .bind(&pkey)
            .bind(move_uci)
            .fetch_one(&mut *tx)
            .await?
        }
    };

    tx.commit().await?;
    Ok(RepertoireMoveView {
        move_id: row.get("move_id"),
        side: row.get("side"),
        position_key: row.get("position_key"),
        root_fen: row.get("root_fen"),
        move_uci: row.get("move_uci"),
        source: row.get("source"),
        created_at: row.get("created_at"),
    })
}

pub async fn delete_repertoire_move(
    pool: &PgPool,
    principal_id: &str,
    move_id: &str,
) -> Result<(), StorageError> {
    if !crate::http::valid_identifier(move_id) {
        return Err(StorageError::NotFound);
    }
    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;
    let updated = sqlx::query(
        "UPDATE c2gm.repertoire_moves
         SET active = false, removed_at = clock_timestamp()
         WHERE move_id = $1
           AND principal_id IN (SELECT c2gm.principal_scope($2))
           AND active = true",
    )
    .bind(move_id)
    .bind(principal_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(StorageError::NotFound);
    }
    tx.commit().await?;
    Ok(())
}

pub async fn import_repertoire_pgn(
    pool: &PgPool,
    principal_id: &str,
    command_key: &str,
    side: &str,
    pgn: &str,
) -> Result<Value, StorageError> {
    if !matches!(side, "w" | "b") {
        return Err(StorageError::Invalid("INVALID_REPERTOIRE_SIDE"));
    }
    let cfg = {
        let mut conn = pool.acquire().await?;
        let spec = settings::current_spec_conn(&mut conn)
            .await
            .unwrap_or_default();
        RepertoireConfig::from_settings_value(spec.repertoire.as_ref())
            .map_err(StorageError::Invalid)?
    };
    let extract = parse_pgn_for_side(pgn.to_owned(), side.to_owned(), &cfg).await?;
    let unique_entries = dedup_candidates(&extract);
    if unique_entries.is_empty() {
        return Err(StorageError::Invalid("NO_REPERTOIRE_MOVES_IN_PGN"));
    }
    let digest = command_digest(json!({
        "side": side,
        "pgnSha256": sha256_hex(pgn),
    }))?;

    with_receipt(
        pool,
        principal_id,
        "IMPORT_REPERTOIRE_PGN",
        command_key,
        &digest,
        async |tx| {
            let mut inserted_count = 0usize;
            let mut already_active = 0usize;
            for (s, pkey, rfen, uci) in &unique_entries {
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                       SELECT FROM c2gm.repertoire_moves
                       WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                         AND side = $2 AND position_key = $3 AND move_uci = $4 AND active = true
                     )",
                )
                .bind(principal_id)
                .bind(s)
                .bind(pkey)
                .bind(uci)
                .fetch_one(&mut **tx)
                .await?;
                if exists {
                    already_active += 1;
                    continue;
                }
                let mid = format!(
                    "repmv-{}",
                    random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
                );
                let res = sqlx::query(
                    "INSERT INTO c2gm.repertoire_moves(
                       move_id, principal_id, side, position_key, root_fen, move_uci, source
                     ) VALUES($1, $2, $3, $4, $5, $6, 'PGN_IMPORT')
                     ON CONFLICT (principal_id, side, position_key, move_uci) WHERE active DO NOTHING",
                )
                .bind(&mid)
                .bind(principal_id)
                .bind(s)
                .bind(pkey)
                .bind(rfen)
                .bind(uci)
                .execute(&mut **tx)
                .await?;
                if res.rows_affected() > 0 {
                    inserted_count += 1;
                } else {
                    already_active += 1;
                }
            }

            let mut lines_by_fen: Vec<(String, Vec<Vec<String>>)> = Vec::new();
            for b in &extract.branches {
                lines_by_fen.push((b.root_fen.clone(), vec![b.moves.clone()]));
            }
            let shown_refs: Vec<ShownBoard<'_>> = lines_by_fen
                .iter()
                .map(|(rfen, lines)| ShownBoard {
                    root_fen: rfen,
                    lines,
                })
                .collect();
            let exposures_recorded =
                record_shown(tx, principal_id, &shown_refs, ExposureSource::OwnLine).await?;

            Ok(json!({
                "side": side,
                "imported": inserted_count,
                "alreadyActive": already_active,
                "totalExtracted": unique_entries.len(),
                "exposuresRecorded": exposures_recorded,
            }))
        },
    )
    .await
}

pub async fn list_proposals(
    pool: &PgPool,
    principal_id: &str,
    side: Option<&str>,
) -> Result<Value, StorageError> {
    if let Some(s) = side
        && !matches!(s, "w" | "b")
    {
        return Err(StorageError::Invalid("INVALID_REPERTOIRE_SIDE"));
    }
    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;
    let spec = settings::current_spec_conn(&mut tx)
        .await
        .unwrap_or_default();
    let cfg = RepertoireConfig::from_settings_value(spec.repertoire.as_ref())
        .map_err(StorageError::Invalid)?;

    let rows = sqlx::query(
        "SELECT side, position_key, min(root_fen) AS root_fen,
                array_agg(move_uci ORDER BY move_uci ASC) AS moves
         FROM c2gm.repertoire_moves
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND active = true
           AND ($2::text IS NULL OR side = $2)
         GROUP BY side, position_key
         ORDER BY side ASC, position_key ASC
         LIMIT $3",
    )
    .bind(principal_id)
    .bind(side)
    .bind(i64::try_from(cfg.max_proposals_per_request).unwrap_or(50))
    .fetch_all(&mut *tx)
    .await?;

    let mut proposals = Vec::with_capacity(rows.len());
    let mut board_lines: Vec<(String, Vec<Vec<String>>)> = Vec::with_capacity(rows.len());
    for r in rows {
        let s: String = r.get("side");
        let pkey: String = r.get("position_key");
        let rfen: String = r.get("root_fen");
        let moves: Vec<String> = r.get("moves");
        let lines: Vec<Vec<String>> = moves.iter().map(|m| vec![m.clone()]).collect();
        board_lines.push((rfen.clone(), lines));
        proposals.push(RepertoireProposal {
            side: s,
            position_key: pkey,
            root_fen: rfen,
            moves,
        });
    }

    let shown: Vec<ShownBoard<'_>> = board_lines
        .iter()
        .map(|(rfen, lines)| ShownBoard {
            root_fen: rfen,
            lines,
        })
        .collect();
    let exposures_recorded =
        record_shown(&mut tx, principal_id, &shown, ExposureSource::OwnLine).await?;

    tx.commit().await?;
    Ok(json!({
        "proposals": proposals,
        "exposuresRecorded": exposures_recorded,
    }))
}

pub async fn start_recall(
    pool: &PgPool,
    principal_id: &str,
    command_key: &str,
    side: Option<&str>,
    position_key_opt: Option<&str>,
    mode: &str,
) -> Result<Value, StorageError> {
    if !matches!(mode, "GUIDED" | "STANDARD" | "STRICT_OTB") {
        return Err(StorageError::Invalid("INVALID_MODE"));
    }
    if let Some(s) = side
        && !matches!(s, "w" | "b")
    {
        return Err(StorageError::Invalid("INVALID_REPERTOIRE_SIDE"));
    }
    let normalized_key = match position_key_opt {
        Some(raw) => {
            if raw.split_whitespace().count() == 6 {
                Some(position_key(raw).map_err(|e| StorageError::Invalid(e.code()))?)
            } else {
                Some(raw.to_owned())
            }
        }
        None => None,
    };

    let digest = command_digest(json!({
        "side": side,
        "positionKey": normalized_key,
        "mode": mode,
    }))?;

    with_entitled_receipt(
        pool,
        principal_id,
        "START_REPERTOIRE_RECALL",
        command_key,
        &digest,
        async |tx| {
            require_pro_in_tx(tx, principal_id).await?;

            let target_row = sqlx::query(
                "SELECT side, position_key, min(root_fen) AS root_fen
                 FROM c2gm.repertoire_moves rm
                 WHERE rm.principal_id IN (SELECT c2gm.principal_scope($1))
                   AND rm.active = true
                   AND ($2::text IS NULL OR rm.side = $2)
                   AND ($3::text IS NULL OR rm.position_key = $3)
                 GROUP BY rm.side, rm.position_key
                 ORDER BY (
                   SELECT count(*)
                   FROM c2gm.runs r
                   JOIN c2gm.positions p USING(position_id)
                   JOIN c2gm.exercise_versions ev USING(exercise_version_id)
                   WHERE r.principal_id IN (SELECT c2gm.principal_scope($1))
                     AND p.position_key = rm.position_key
                     AND ev.truth_source_type = 'REPERTOIRE'
                 ) ASC, rm.side ASC, rm.position_key ASC
                 LIMIT 1",
            )
            .bind(principal_id)
            .bind(side)
            .bind(&normalized_key)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::Invalid("NO_REPERTOIRE_POSITIONS"))?;

            let target_side: String = target_row.get("side");
            let target_pkey: String = target_row.get("position_key");
            let target_fen: String = target_row.get("root_fen");

            let expected_moves: Vec<String> = sqlx::query_scalar(
                "SELECT move_uci
                 FROM c2gm.repertoire_moves
                 WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                   AND side = $2 AND position_key = $3 AND active = true
                 ORDER BY move_uci ASC",
            )
            .bind(principal_id)
            .bind(&target_side)
            .bind(&target_pkey)
            .fetch_all(&mut **tx)
            .await?;
            if expected_moves.is_empty() {
                return Err(StorageError::Invalid("NO_REPERTOIRE_POSITIONS"));
            }

            let rep_digest = sha256_hex(
                &json!({
                    "side": target_side,
                    "positionKey": target_pkey,
                    "moves": expected_moves,
                })
                .to_string(),
            );
            let pos_id = format!(
                "reppos-{}",
                &sha256_hex(&format!("{principal_id}:{target_pkey}"))[..24]
            );
            let item_id = format!(
                "repitem-{}",
                &sha256_hex(&format!("{principal_id}:{target_side}:{target_pkey}"))[..24]
            );

            sqlx::query(
                "INSERT INTO c2gm.positions(
                   position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key
                 ) VALUES($1, $2, $3, $4, 'SYNTHETIC', $5, $6)
                 ON CONFLICT (position_id) DO NOTHING",
            )
            .bind(&pos_id)
            .bind(&target_fen)
            .bind(json!({"startFen": target_fen, "moves": [], "completeness": "PARTIAL"}))
            .bind(json!({"kind": "REPERTOIRE", "side": target_side}))
            .bind(principal_id)
            .bind(&target_pkey)
            .execute(&mut **tx)
            .await?;

            sqlx::query(
                "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
                 VALUES($1, 'TRAINING', $2, $3, 'SYNTHETIC')
                 ON CONFLICT (item_id) DO NOTHING",
            )
            .bind(&item_id)
            .bind(principal_id)
            .bind(json!({"sourceId": "personal-repertoire", "side": target_side}))
            .execute(&mut **tx)
            .await?;

            let truth_doc = KeyTruthDocument::Repertoire {
                expected_moves: expected_moves.clone(),
                verification: TruthVerification {
                    verification_id: format!("ver-rep-{}", &rep_digest[..12]),
                    manifest_sha256: rep_digest.clone(),
                    depth: None,
                    margin_cp: None,
                    readings: Vec::new(),
                },
                explanation: "Matches your saved repertoire.".to_owned(),
            };
            let truth_val = serde_json::to_value(&truth_doc)
                .map_err(|_| StorageError::Invalid("INVALID_TRUTH_DOC"))?;

            let item_def = ItemDefinitionFile {
                item_id: item_id.clone(),
                pool: ExercisePool::Training,
                access: ItemAccess::Free,
                skill: ExerciseSkill::Opening,
                theme: "repertoire".to_owned(),
                depth: ExerciseDepth::Fluency,
                truth_source_type: TruthSourceType::Repertoire,
                default_review_policy: ReviewPolicy::Immediate,
                interaction: ExerciseInteraction::Single,
                answer_kind: AnswerKind::OnePly,
                difficulty_band: 2,
                review_form: ReviewForm::ExactPosition,
                must_know: false,
                drill: ExerciseDrill::NextMove,
                position: ItemPositionSpec {
                    position_id: pos_id.clone(),
                    root_fen: target_fen.clone(),
                    history: PositionHistory {
                        start_fen: target_fen.clone(),
                        moves: Vec::new(),
                        completeness: "PARTIAL".to_owned(),
                    },
                },
                prompt: ExercisePrompt {
                    question: Some("Play your repertoire move.".to_owned()),
                    closed_answer: None,
                    reasons: Vec::new(),
                    free_text_reason: false,
                },
                truth: truth_val,
                explanation: "Matches your saved repertoire.".to_owned(),
                source: ItemSourceSpec {
                    source_id: "personal-repertoire".to_owned(),
                    rights_tag: ItemRightsTag::Own,
                    locator: format!("repertoire:{principal_id}:{target_side}"),
                    reference: None,
                },
                tempting_non_members: Vec::new(),
                readings: None,
            };

            let candidate_sha = item_def
                .content_digest()
                .map_err(StorageError::Invalid)?;

            let current_ev: Option<(String, Option<String>, Option<String>, String)> = sqlx::query_as(
                "SELECT exercise_version_id::text, content_sha256::text, verification_sha256::text, status
                 FROM c2gm.exercise_versions
                 WHERE item_id = $1
                 ORDER BY version_number DESC
                 LIMIT 1",
            )
            .bind(&item_id)
            .fetch_optional(&mut **tx)
            .await?;

            let exercise_version_id = match current_ev {
                Some((ev_id, Some(csha), Some(vsha), st))
                    if csha == candidate_sha && vsha == rep_digest && st == "VALIDATED" =>
                {
                    ev_id
                }
                _ => {
                    let target_version_id = format!(
                        "repev-{}",
                        random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
                    );
                    let admitted = admit(
                        tx,
                        AdmissionCandidate {
                            item: &item_def,
                            target_version_id: &target_version_id,
                            caller_principal_id: Some(principal_id),
                            repertoire_digest: Some(&rep_digest),
                        },
                    )
                    .await
                    .map_err(|err| match err {
                        StorageError::Database(db_err)
                            if db_err
                                .as_database_error()
                                .and_then(|d| d.constraint())
                                == Some("pool_position_disjoint") =>
                        {
                            StorageError::Invalid("POOL_POSITION_DISJOINT")
                        }
                        other => other,
                    })?;
                    admitted.exercise_version_id
                }
            };

            let mut seen_line = Vec::with_capacity(expected_moves.len());
            for mv in &expected_moves {
                seen_line.push(vec![mv.clone()]);
            }
            record_shown(
                tx,
                principal_id,
                &[ShownBoard {
                    root_fen: &target_fen,
                    lines: &seen_line,
                }],
                ExposureSource::OwnLine,
            )
            .await?;

            create_run(
                tx,
                principal_id,
                &StartRun {
                    command_key,
                    position_id: &pos_id,
                    exercise_version_id: Some(&exercise_version_id),
                    mode,
                    drill: "NEXT_MOVE",
                    linked_run_id: None,
                    purpose: RunPurpose::Practice,
                    force_next_move_immediate: false,
                },
            )
            .await
        },
    )
    .await
}
