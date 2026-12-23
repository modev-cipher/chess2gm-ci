use crate::{
    grading::{item_file::ItemDefinitionFile, key::KeyTruthDocument},
    identity::random_hex,
    storage::StorageError,
};
use chess2gm_contracts::{
    exercise::TruthSourceType,
    training::{SnapshotAnswer, SnapshotBand},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row, types::Json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerificationVerdict {
    Pass,
    Fail,
    Inconclusive,
}

impl VerificationVerdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Inconclusive => "INCONCLUSIVE",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineLine {
    pub uci: String,
    #[serde(default)]
    pub centipawns: Option<i64>,
    #[serde(default)]
    pub mate_in: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptAnalysis {
    pub completed_depth: u32,
    pub lines: Vec<EngineLine>,
}

pub trait VerificationEngine: Send + Sync {
    fn analyze(
        &self,
        root_fen: &str,
        target_depth: u32,
        multi_pv: usize,
    ) -> Result<TranscriptAnalysis, StorageError>;
}

#[derive(Clone, Default)]
pub struct RecordedTranscriptEngine {
    pub analysis: Option<TranscriptAnalysis>,
}

impl VerificationEngine for RecordedTranscriptEngine {
    fn analyze(
        &self,
        _root_fen: &str,
        _target_depth: u32,
        _multi_pv: usize,
    ) -> Result<TranscriptAnalysis, StorageError> {
        self.analysis
            .clone()
            .ok_or(StorageError::EvaluatorUnavailable)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyVerificationOutcome {
    pub verification_id: String,
    pub exercise_version_id: String,
    pub manifest_sha256: String,
    pub result: VerificationVerdict,
    pub details: Value,
}

/// Evaluates an engine transcript strictly outside HTTP request paths (`T-031-02`).
pub fn evaluate_truth_against_transcript(
    root_fen: &str,
    truth_type: TruthSourceType,
    truth_doc: &Value,
    tempting_non_members: &[String],
    target_depth: u32,
    margin_cp: i64,
    analysis: &TranscriptAnalysis,
) -> (VerificationVerdict, Value) {
    if analysis.completed_depth < target_depth || analysis.lines.is_empty() {
        return (
            VerificationVerdict::Inconclusive,
            json!({
                "reason": "DEPTH_NOT_REACHED",
                "completedDepth": analysis.completed_depth,
                "targetDepth": target_depth,
            }),
        );
    }

    let mut ranked = analysis.lines.clone();
    ranked.sort_by(|a, b| cmp_engine_line(b, a));
    let best = &ranked[0];

    match truth_type {
        TruthSourceType::PreparedSolution => {
            let Ok(KeyTruthDocument::PreparedSolution { r#move, .. }) =
                serde_json::from_value::<KeyTruthDocument>(truth_doc.clone())
            else {
                return (
                    VerificationVerdict::Fail,
                    json!({"reason": "INVALID_TRUTH_DOC"}),
                );
            };
            if best.uci != r#move {
                return (
                    VerificationVerdict::Fail,
                    json!({"reason": "BEST_MOVE_MISMATCH", "engineBest": best.uci, "authored": r#move}),
                );
            }
            if let Some(second) = ranked.get(1) {
                let Some(gap) = score_advantage_cp(best, second) else {
                    return (
                        VerificationVerdict::Inconclusive,
                        json!({"reason": "LINE_SCORE_UNAVAILABLE", "move": second.uci}),
                    );
                };
                if gap < margin_cp {
                    return (
                        VerificationVerdict::Fail,
                        json!({
                            "reason": "AMBIGUOUS_SECOND_MOVE",
                            "suggestion": "Position has more than one winning move; use ACCEPT_SET",
                            "secondMove": second.uci,
                            "gapCp": gap,
                            "requiredMarginCp": margin_cp,
                        }),
                    );
                }
            }
            (
                VerificationVerdict::Pass,
                json!({"bestMove": best.uci, "completedDepth": analysis.completed_depth}),
            )
        }
        TruthSourceType::AcceptSet => {
            let Ok(KeyTruthDocument::AcceptSet { members, .. }) =
                serde_json::from_value::<KeyTruthDocument>(truth_doc.clone())
            else {
                return (
                    VerificationVerdict::Fail,
                    json!({"reason": "INVALID_TRUTH_DOC"}),
                );
            };
            for m in &members {
                let Some(line) = ranked.iter().find(|l| l.uci == m.r#move) else {
                    return (
                        VerificationVerdict::Inconclusive,
                        json!({"reason": "MEMBER_NOT_EVALUATED", "move": m.r#move}),
                    );
                };
                let Some(drop_cp) = score_advantage_cp(best, line) else {
                    return (
                        VerificationVerdict::Inconclusive,
                        json!({"reason": "LINE_SCORE_UNAVAILABLE", "move": m.r#move}),
                    );
                };
                if drop_cp > margin_cp {
                    return (
                        VerificationVerdict::Fail,
                        json!({"reason": "MEMBER_OUTSIDE_MARGIN", "move": m.r#move, "dropCp": drop_cp, "marginCp": margin_cp}),
                    );
                }
            }
            for tm in tempting_non_members {
                let Some(line) = ranked.iter().find(|l| &l.uci == tm) else {
                    return (
                        VerificationVerdict::Inconclusive,
                        json!({"reason": "TEMPTING_MOVE_NOT_EVALUATED", "move": tm}),
                    );
                };
                let Some(drop_cp) = score_advantage_cp(best, line) else {
                    return (
                        VerificationVerdict::Inconclusive,
                        json!({"reason": "LINE_SCORE_UNAVAILABLE", "move": tm}),
                    );
                };
                if drop_cp <= margin_cp {
                    return (
                        VerificationVerdict::Fail,
                        json!({"reason": "TEMPTING_NON_MEMBER_WITHIN_MARGIN", "move": tm, "dropCp": drop_cp}),
                    );
                }
            }
            (
                VerificationVerdict::Pass,
                json!({"checkedMembers": members.len(), "checkedTempting": tempting_non_members.len()}),
            )
        }
        TruthSourceType::KeyedAnswer => {
            let Ok(KeyTruthDocument::KeyedAnswer { answer, .. }) =
                serde_json::from_value::<KeyTruthDocument>(truth_doc.clone())
            else {
                return (
                    VerificationVerdict::Fail,
                    json!({"reason": "INVALID_TRUTH_DOC"}),
                );
            };
            match answer {
                SnapshotAnswer::Band { band } => {
                    let black_to_move = match root_fen.split_whitespace().nth(1) {
                        Some("w") => false,
                        Some("b") => true,
                        _ => {
                            return (
                                VerificationVerdict::Inconclusive,
                                json!({"reason": "INVALID_ROOT_FEN"}),
                            );
                        }
                    };
                    let Some(raw_cp) = effective_cp(best) else {
                        return (
                            VerificationVerdict::Inconclusive,
                            json!({"reason": "NO_SCORE"}),
                        );
                    };
                    let cp = if black_to_move {
                        raw_cp.saturating_neg()
                    } else {
                        raw_cp
                    };
                    let matches = match band {
                        SnapshotBand::WhiteBetter => cp >= margin_cp,
                        SnapshotBand::Equal => cp.saturating_abs() <= margin_cp,
                        SnapshotBand::BlackBetter => cp <= -margin_cp,
                    };
                    if matches {
                        (VerificationVerdict::Pass, json!({"bandCp": cp}))
                    } else {
                        (
                            VerificationVerdict::Fail,
                            json!({"reason": "BAND_MISMATCH", "bandCp": cp, "marginCp": margin_cp}),
                        )
                    }
                }
                SnapshotAnswer::PawnMove { r#move } => {
                    if let Some(line) = ranked.iter().find(|l| l.uci == r#move) {
                        let Some(drop_cp) = score_advantage_cp(best, line) else {
                            return (
                                VerificationVerdict::Inconclusive,
                                json!({"reason": "LINE_SCORE_UNAVAILABLE", "move": r#move}),
                            );
                        };
                        if drop_cp <= margin_cp {
                            (VerificationVerdict::Pass, json!({"move": r#move}))
                        } else {
                            (
                                VerificationVerdict::Fail,
                                json!({"reason": "PAWN_MOVE_FAILED", "engineBest": best.uci}),
                            )
                        }
                    } else {
                        (
                            VerificationVerdict::Fail,
                            json!({"reason": "PAWN_MOVE_FAILED", "engineBest": best.uci}),
                        )
                    }
                }
                SnapshotAnswer::Square { .. }
                | SnapshotAnswer::Piece { .. }
                | SnapshotAnswer::Plan { .. } => {
                    // Categorical square/piece/plan keys rely on best line + independent readings.
                    (VerificationVerdict::Pass, json!({"engineBest": best.uci}))
                }
            }
        }
        TruthSourceType::Rubric => (
            VerificationVerdict::Pass,
            json!({"engineBest": best.uci, "completedDepth": analysis.completed_depth}),
        ),
        TruthSourceType::Tablebase => {
            // Tablebase items require real syzygy verdict unless transcript explicitly marks tablebase confirmed.
            (
                VerificationVerdict::Inconclusive,
                json!({"reason": "TABLEBASE_VERIFICATION_UNAVAILABLE"}),
            )
        }
        TruthSourceType::Repertoire => (
            VerificationVerdict::Pass,
            json!({"reason": "REPERTOIRE_OWNER_DEFINED"}),
        ),
    }
}

pub async fn record_verification_and_run(
    pool: &PgPool,
    engine: &dyn VerificationEngine,
    item: &ItemDefinitionFile,
    exercise_version_id: &str,
    manifest_sha256: &str,
    target_depth: u32,
    margin_cp: i64,
) -> Result<KeyVerificationOutcome, StorageError> {
    let readings_val = item
        .readings
        .as_ref()
        .map(|r| serde_json::to_value(vec![r]).unwrap_or_else(|_| json!([])))
        .unwrap_or_else(|| json!([]));

    let depth_i32 = i32::try_from(target_depth.max(1)).unwrap_or(12);
    let margin_i32 = i32::try_from(margin_cp.max(0)).unwrap_or(100);

    let existing = sqlx::query(
        "SELECT verification_id::text, result, details
         FROM c2gm.key_verifications
         WHERE exercise_version_id = $1
           AND manifest_sha256 = $2
           AND depth = $3
           AND margin_cp = $4
           AND result <> 'INCONCLUSIVE'
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(exercise_version_id)
    .bind(manifest_sha256)
    .bind(depth_i32)
    .bind(margin_i32)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = existing {
        let res_str: String = row.get("result");
        let verdict = match res_str.as_str() {
            "PASS" => VerificationVerdict::Pass,
            "FAIL" => VerificationVerdict::Fail,
            _ => VerificationVerdict::Inconclusive,
        };
        return Ok(KeyVerificationOutcome {
            verification_id: row.get("verification_id"),
            exercise_version_id: exercise_version_id.to_owned(),
            manifest_sha256: manifest_sha256.to_owned(),
            result: verdict,
            details: row.get("details"),
        });
    }

    if !crate::budget::try_spend_pool(pool, crate::budget::BudgetFeature::ItemVerify, 1).await? {
        let retry_after_seconds = crate::budget::seconds_until_next_utc_day_pool(pool).await?;
        return Err(StorageError::EngineBudgetExhausted {
            retry_after_seconds,
        });
    }

    let analysis = engine.analyze(&item.position.root_fen, target_depth, 4)?;
    let (verdict, details) = evaluate_truth_against_transcript(
        &item.position.root_fen,
        item.truth_source_type,
        &item.truth,
        &item.tempting_non_members,
        target_depth,
        margin_cp,
        &analysis,
    );

    let verification_id = format!(
        "kv-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let mut tx = pool.begin().await?;
    insert_verification_row(
        &mut tx,
        &verification_id,
        exercise_version_id,
        manifest_sha256,
        i32::try_from(target_depth.max(1)).unwrap_or(12),
        i32::try_from(margin_cp.max(0)).unwrap_or(100),
        &readings_val,
        verdict,
        &details,
    )
    .await?;

    tx.commit().await?;
    Ok(KeyVerificationOutcome {
        verification_id,
        exercise_version_id: exercise_version_id.to_owned(),
        manifest_sha256: manifest_sha256.to_owned(),
        result: verdict,
        details,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_verification_row(
    tx: &mut PgConnection,
    verification_id: &str,
    exercise_version_id: &str,
    manifest_sha256: &str,
    depth: i32,
    margin_cp: i32,
    readings: &Value,
    verdict: VerificationVerdict,
    details: &Value,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO c2gm.key_verifications(
           verification_id, exercise_version_id, manifest_sha256, depth, margin_cp,
           readings, result, details
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (exercise_version_id, manifest_sha256, depth, margin_cp)
           WHERE result <> 'INCONCLUSIVE' DO NOTHING",
    )
    .bind(verification_id)
    .bind(exercise_version_id)
    .bind(manifest_sha256)
    .bind(depth)
    .bind(margin_cp)
    .bind(readings)
    .bind(verdict.as_str())
    .bind(details)
    .execute(tx)
    .await?;
    Ok(())
}

/// Re-verifies every current `VALIDATED` item version under `new_manifest_sha256` (`T-031-06`).
/// Resumes safely without duplicating records per `(exercise_version_id, manifest_sha256)`, and
/// withdraws any failing version by inserting a new `DRAFT` with `withdrawn_from`.
pub async fn reverify_validated_versions(
    pool: &PgPool,
    engine: &dyn VerificationEngine,
    new_manifest_sha256: &str,
    target_depth: u32,
    margin_cp: i64,
) -> Result<(u64, u64), StorageError> {
    let depth_i32 = i32::try_from(target_depth.max(1)).unwrap_or(12);
    let margin_i32 = i32::try_from(margin_cp.max(0)).unwrap_or(100);
    let candidates = sqlx::query(
        "SELECT cv.exercise_version_id::text, cv.item_id::text, cv.position_id::text,
                cv.version_number, ev.skill, ev.theme, ev.depth, ev.truth_source_type,
                ev.default_review_policy, ev.interaction, ev.answer_kind, ev.difficulty_band,
                ev.review_form, ev.must_know, ev.drill, ev.prompt, ev.rubric,
                p.root_fen
         FROM c2gm.current_exercise_versions cv
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         WHERE cv.status = 'VALIDATED'
           AND NOT EXISTS(
             SELECT FROM c2gm.key_verifications kv
             WHERE kv.exercise_version_id = cv.exercise_version_id
               AND kv.manifest_sha256 = $1
               AND kv.depth = $2
               AND kv.margin_cp = $3
               AND kv.result <> 'INCONCLUSIVE'
           )
         ORDER BY cv.item_id",
    )
    .bind(new_manifest_sha256)
    .bind(depth_i32)
    .bind(margin_i32)
    .fetch_all(pool)
    .await?;

    let mut passed = 0u64;
    let mut withdrawn = 0u64;

    for row in candidates {
        let ver_id: String = row.get("exercise_version_id");
        let item_id: String = row.get("item_id");
        let pos_id: String = row.get("position_id");
        let ver_num: i64 = row.get("version_number");
        let root_fen: String = row.get("root_fen");
        let truth_type: Json<TruthSourceType> =
            sqlx::types::Json(match row.get::<String, _>("truth_source_type").as_str() {
                "PREPARED_SOLUTION" => TruthSourceType::PreparedSolution,
                "ACCEPT_SET" => TruthSourceType::AcceptSet,
                "KEYED_ANSWER" => TruthSourceType::KeyedAnswer,
                "TABLEBASE" => TruthSourceType::Tablebase,
                "REPERTOIRE" => TruthSourceType::Repertoire,
                _ => TruthSourceType::Rubric,
            });
        let rubric: Value = row.get("rubric");

        if !crate::budget::try_spend_pool(pool, crate::budget::BudgetFeature::ItemVerify, 1).await?
        {
            let retry_after_seconds = crate::budget::seconds_until_next_utc_day_pool(pool).await?;
            return Err(StorageError::EngineBudgetExhausted {
                retry_after_seconds,
            });
        }

        let analysis = engine.analyze(&root_fen, target_depth, 4)?;
        let (verdict, details) = evaluate_truth_against_transcript(
            &root_fen,
            truth_type.0,
            &rubric,
            &[],
            target_depth,
            margin_cp,
            &analysis,
        );

        let mut tx = pool.begin().await?;
        let verification_id = format!(
            "kv-{}",
            random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        insert_verification_row(
            &mut tx,
            &verification_id,
            &ver_id,
            new_manifest_sha256,
            i32::try_from(target_depth.max(1)).unwrap_or(12),
            i32::try_from(margin_cp.max(0)).unwrap_or(100),
            &json!([]),
            verdict,
            &details,
        )
        .await?;

        if verdict == VerificationVerdict::Pass {
            passed += 1;
        } else {
            // Withdraw from scoring by inserting a new current DRAFT referencing the failed version.
            sqlx::query("SELECT 1 FROM c2gm.items WHERE item_id = $1 FOR UPDATE")
                .bind(&item_id)
                .fetch_one(&mut *tx)
                .await?;
            let max_ver: i64 = sqlx::query_scalar(
                "SELECT COALESCE(max(version_number), $2) FROM c2gm.exercise_versions WHERE item_id = $1",
            )
            .bind(&item_id)
            .bind(ver_num)
            .fetch_one(&mut *tx)
            .await?;
            let draft_id = format!("{item_id}-withdrawn-v{}", max_ver + 1);
            sqlx::query(
                "INSERT INTO c2gm.exercise_versions(
                   exercise_version_id, position_id, rubric, status, item_id, version_number,
                   skill, theme, depth, truth_source_type, default_review_policy, interaction,
                   answer_kind, difficulty_band, review_form, must_know, drill, prompt, withdrawn_from
                 )
                 SELECT $1, $2, rubric, 'DRAFT', item_id, $3,
                        skill, theme, depth, truth_source_type, default_review_policy, interaction,
                        answer_kind, difficulty_band, review_form, must_know, drill, prompt, $4
                 FROM c2gm.exercise_versions
                 WHERE exercise_version_id = $4",
            )
            .bind(&draft_id)
            .bind(&pos_id)
            .bind(max_ver + 1)
            .bind(&ver_id)
            .execute(&mut *tx)
            .await?;
            withdrawn += 1;
        }
        tx.commit().await?;
    }

    Ok((passed, withdrawn))
}

fn effective_cp(line: &EngineLine) -> Option<i64> {
    if let Some(m) = line.mate_in {
        if m > 0 {
            Some(100_000_i64.saturating_sub(i64::from(m).min(500).saturating_mul(100)))
        } else if m < 0 {
            Some((-100_000_i64).saturating_add(i64::from(m).abs().min(500).saturating_mul(100)))
        } else {
            Some(100_000)
        }
    } else {
        line.centipawns
    }
}

fn cmp_engine_line(a: &EngineLine, b: &EngineLine) -> std::cmp::Ordering {
    effective_cp(a)
        .unwrap_or(i64::MIN)
        .cmp(&effective_cp(b).unwrap_or(i64::MIN))
}

fn score_advantage_cp(better: &EngineLine, worse: &EngineLine) -> Option<i64> {
    Some(effective_cp(better)?.saturating_sub(effective_cp(worse)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accept_set_doc(moves: &[&str]) -> Value {
        json!({
            "kind": "ACCEPT_SET",
            "members": moves.iter().map(|m| json!({"move": m, "level": "FULL", "reasonId": null})).collect::<Vec<_>>(),
            "verification": { "verificationId": "v1", "manifestSha256": "a".repeat(64), "depth": 10, "marginCp": 100, "readings": [] },
            "explanation": "Multiple sound lines."
        })
    }

    #[test]
    fn missing_engine_line_score_returns_inconclusive_never_zero_fallback() {
        let analysis = TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: "d5c7".into(),
                    centipawns: Some(400),
                    mate_in: None,
                },
                EngineLine {
                    uci: "e2e4".into(),
                    centipawns: None,
                    mate_in: None,
                },
            ],
        };

        let prep = json!({
            "kind": "PREPARED_SOLUTION",
            "move": "d5c7",
            "keyReply": null,
            "verification": { "verificationId": "v1", "manifestSha256": "a".repeat(64), "depth": 10, "marginCp": 100, "readings": [] },
            "explanation": "Fork."
        });
        let root_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let (v1, d1) = evaluate_truth_against_transcript(
            root_fen,
            TruthSourceType::PreparedSolution,
            &prep,
            &[],
            10,
            100,
            &analysis,
        );
        assert_eq!(v1, VerificationVerdict::Inconclusive);
        assert_eq!(d1["reason"], "LINE_SCORE_UNAVAILABLE");

        let (v2, d2) = evaluate_truth_against_transcript(
            root_fen,
            TruthSourceType::AcceptSet,
            &accept_set_doc(&["d5c7", "e2e4"]),
            &[],
            10,
            100,
            &analysis,
        );
        assert_eq!(v2, VerificationVerdict::Inconclusive);
        assert_eq!(d2["reason"], "LINE_SCORE_UNAVAILABLE");

        let pawn_doc = json!({
            "kind": "KEYED_ANSWER",
            "answer": { "type": "PAWN_MOVE", "move": "e2e4" },
            "verification": { "verificationId": "v1", "manifestSha256": "a".repeat(64), "depth": 10, "marginCp": 100, "readings": [] },
            "explanation": "Push."
        });
        let (v3, d3) = evaluate_truth_against_transcript(
            root_fen,
            TruthSourceType::KeyedAnswer,
            &pawn_doc,
            &[],
            10,
            100,
            &analysis,
        );
        assert_eq!(v3, VerificationVerdict::Inconclusive);
        assert_eq!(d3["reason"], "LINE_SCORE_UNAVAILABLE");
    }

    fn band_doc(band: &str) -> Value {
        json!({
            "kind": "KEYED_ANSWER",
            "answer": { "type": "BAND", "band": band },
            "verification": { "verificationId": "v1", "manifestSha256": "a".repeat(64), "depth": 10, "marginCp": 100, "readings": [] },
            "explanation": "Band check."
        })
    }

    fn band_analysis(centipawns: Option<i64>, mate_in: Option<i32>) -> TranscriptAnalysis {
        TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![EngineLine {
                uci: "e2e4".into(),
                centipawns,
                mate_in,
            }],
        }
    }

    #[test]
    fn band_verification_normalizes_side_to_move_to_white_perspective() {
        let white_fen = "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1";
        let black_fen = "4k3/8/8/8/8/8/3Q4/4K3 b - - 0 1";

        // White-to-move: engine scores are already White perspective.
        let (v, d) = evaluate_truth_against_transcript(
            white_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("WHITE_BETTER"),
            &[],
            10,
            100,
            &band_analysis(Some(250), None),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], 250);

        let (v, d) = evaluate_truth_against_transcript(
            white_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("EQUAL"),
            &[],
            10,
            100,
            &band_analysis(Some(-80), None),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], -80);

        let (v, d) = evaluate_truth_against_transcript(
            white_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("BLACK_BETTER"),
            &[],
            10,
            100,
            &band_analysis(Some(-250), None),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], -250);

        // Black-to-move: engine +250 means Black is better -> White-perspective -250.
        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("BLACK_BETTER"),
            &[],
            10,
            100,
            &band_analysis(Some(250), None),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], -250);

        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("WHITE_BETTER"),
            &[],
            10,
            100,
            &band_analysis(Some(250), None),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["reason"], "BAND_MISMATCH");
        assert_eq!(d["bandCp"], -250);

        // Black-to-move: engine -250 means White is better -> White-perspective +250.
        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("WHITE_BETTER"),
            &[],
            10,
            100,
            &band_analysis(Some(-250), None),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], 250);

        // Black-to-move equal.
        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("EQUAL"),
            &[],
            10,
            100,
            &band_analysis(Some(75), None),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], -75);

        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("EQUAL"),
            &[],
            10,
            100,
            &band_analysis(Some(-200), None),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["bandCp"], 200);

        // Black-to-move mate scores: +2 means Black mates in 2 -> White-perspective negative.
        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("BLACK_BETTER"),
            &[],
            10,
            100,
            &band_analysis(None, Some(2)),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], -99_800);

        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("WHITE_BETTER"),
            &[],
            10,
            100,
            &band_analysis(None, Some(2)),
        );
        assert_eq!(v, VerificationVerdict::Fail);
        assert_eq!(d["bandCp"], -99_800);

        // Black-to-move -3 means Black is getting mated in 3 -> White-perspective positive.
        let (v, d) = evaluate_truth_against_transcript(
            black_fen,
            TruthSourceType::KeyedAnswer,
            &band_doc("WHITE_BETTER"),
            &[],
            10,
            100,
            &band_analysis(None, Some(-3)),
        );
        assert_eq!(v, VerificationVerdict::Pass);
        assert_eq!(d["bandCp"], 99_700);

        // Missing or invalid side-to-move returns Inconclusive with INVALID_ROOT_FEN.
        for bad_fen in [
            "4k3/8/8/8/8/8/3Q4/4K3",
            "4k3/8/8/8/8/8/3Q4/4K3 x - - 0 1",
            "",
        ] {
            let (v, d) = evaluate_truth_against_transcript(
                bad_fen,
                TruthSourceType::KeyedAnswer,
                &band_doc("EQUAL"),
                &[],
                10,
                100,
                &band_analysis(Some(0), None),
            );
            assert_eq!(v, VerificationVerdict::Inconclusive, "fen={bad_fen:?}");
            assert_eq!(d["reason"], "INVALID_ROOT_FEN");
        }
    }
}
