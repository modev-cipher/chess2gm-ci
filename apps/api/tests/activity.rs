//! PostgreSQL and binary integration tests for activity logging (`T-036-01`) and settings versioning (`T-036-02`).
use std::{path::Path, process::Command, str::FromStr, time::Duration};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig,
    activity::{ActivityEventInput, ActivityKind, record},
    review::abandon::close_abandoned,
    router,
    settings::{self, ApplyOutcome, SettingsSpec},
    storage::{
        Repository, StorageError, migrate,
        outcomes::record_outcome,
        resolutions::{
            ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution,
        },
    },
};
use chess2gm_contracts::{
    exercise::{ReviewPolicy, TruthSourceType},
    outcome::{FaultFamilyOutcome, FaultFamilyStatus, OutcomeLevel, OutcomeRecord},
    views::{RunContext, RunPurpose},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Row, migrate::Migrator, postgres::PgConnectOptions};
use tower::ServiceExt;

#[path = "support/planning.rs"]
mod planning;

const ROOT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MANIFEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OWNER: &str = "activity-owner";

async fn isolated_db(name: &str) -> (PgPool, String, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    let db_name = format!("c2gm_{name}_{}", std::process::id());
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db_name}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;

    let opts = PgConnectOptions::from_str(&url).unwrap().database(&db_name);
    let db_url = replace_database_in_url(&url, &db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db_url, db_name)
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
}

fn replace_database_in_url(url: &str, db_name: &str) -> String {
    let (base, suffix) = match url.split_once('?') {
        Some((head, tail)) => (head, Some(tail)),
        None => (url, None),
    };
    let head = match base.rsplit_once('/') {
        Some((prefix, _)) => format!("{prefix}/{db_name}"),
        None => format!("{base}/{db_name}"),
    };
    match suffix {
        Some(tail) => format!("{head}?{tail}"),
        None => head,
    }
}

fn capture(run: &str, drill: &str) -> Value {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut tree: Value = serde_json::from_str(cases[0]["input"].as_str().unwrap()).unwrap();
    tree["runId"] = json!(run);
    tree["positionId"] = json!("act-pos");
    tree["drill"] = json!(drill);
    tree
}

async fn seed_base(pool: &PgPool) {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let tree: Value = serde_json::from_str(cases[0]["input"].as_str().unwrap()).unwrap();
    let root_fen = tree["rootFen"].as_str().unwrap();
    let key = position_key(root_fen).unwrap();
    let rubric_cases: Value =
        serde_json::from_str(include_str!("fixtures/rubrics/cases.json")).unwrap();
    let rubric = &rubric_cases[0]["rubric"];

    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES($1,'ACCOUNT')")
        .bind(OWNER)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(MANIFEST)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('act-pos',$1,$2,'{}','SYNTHETIC',$3)",
    )
    .bind(root_fen)
    .bind(&tree["history"])
    .bind(key)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES('act-item','TRAINING',NULL,'{}','SYNTHETIC')",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
             exercise_version_id,position_id,rubric,status,verification_sha256,
             item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
             interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
             'act-ex-v1','act-pos',$1,'VALIDATED',$2,
             'act-item',1,'CALCULATION','pin-fork','DEEP_ANALYSIS','RUBRIC','STAGED',
             'SINGLE','TREE',3,'EXACT_POSITION',true,'MIXED','{\"question\":null,\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb
         )",
    )
    .bind(rubric)
    .bind(MANIFEST)
    .execute(pool)
    .await
    .unwrap();
}

struct AuditSeed<'a> {
    run_id: &'a str,
    drill: &'a str,
    sub_id: &'a str,
    audit_id: &'a str,
    status: &'a str,
    flawed: bool,
    previous_submission_id: Option<&'a str>,
}

async fn submit_and_audit(pool: &PgPool, repo: &Repository, seed: AuditSeed<'_>) {
    let tree = capture(seed.run_id, seed.drill);
    let _ = seed.previous_submission_id;
    let accepted = repo
        .accept_submission(OWNER, seed.sub_id, seed.sub_id, MANIFEST, &tree.to_string())
        .await
        .unwrap();
    let (claimed, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text,lease_token FROM c2gm.claim_job('act-worker',30)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(claimed, accepted.job_id);
    let plan = planning::populate_fixture_plan(pool, &accepted.job_id).await;
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$2 WHERE job_id=$1",
    )
    .bind(&accepted.job_id)
    .bind(token)
    .execute(pool)
    .await
    .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'act-worker',$2,$3)")
            .bind(&accepted.job_id)
            .bind(token)
            .bind(plan)
            .fetch_one(pool)
            .await
            .unwrap()
    );
    let faults = if seed.flawed {
        json!([{"faultId":"f1","code":"OMITTED_FORCING_REPLY","nodeId":"root","severity":"MAJOR","reason":"missed reply","evidence":{"positionKey":position_key(ROOT).unwrap()}}])
    } else {
        json!([])
    };
    let grade = (seed.status == "COMPLETE").then(|| {
        if seed.flawed {
            json!({"decision":"NOT_YET","basePoints":0.0,"maxBasePoints":2.0,"penalties":0.0,"earnedPoints":0.0,"maxPoints":2.0,"defenses":[]})
        } else {
            json!({"decision":"FULL","basePoints":2.0,"maxBasePoints":2.0,"penalties":0.0,"earnedPoints":2.0,"maxPoints":2.0,"defenses":[]})
        }
    });
    let finished: bool =
        sqlx::query_scalar("SELECT c2gm.finish_audit($1,'act-worker',$2,$3,$4,$5,$6,'{}')")
            .bind(&accepted.job_id)
            .bind(token)
            .bind(seed.audit_id)
            .bind(seed.status)
            .bind(faults)
            .bind(grade)
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(finished);
}

#[test]
fn one_application_function_inserts_activity_events() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut directories = vec![root.clone()];
    let mut inserts = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path).unwrap().to_ascii_lowercase();
                let flattened = source.split_whitespace().collect::<Vec<_>>().join(" ");
                inserts.extend(std::iter::repeat_n(
                    path.strip_prefix(&root).unwrap().to_owned(),
                    flattened
                        .matches("insert into c2gm.activity_events")
                        .count(),
                ));
            }
        }
    }
    assert_eq!(inserts, [Path::new("activity.rs")]);
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn activity_events_schema_forbids_free_text_and_json_columns() {
    let (pool, _, db_name) = isolated_db("activity_schema").await;

    let columns: Vec<(i16, String, String)> = sqlx::query_as(
        "SELECT a.attnum, a.attname::text, pg_catalog.format_type(a.atttypid, a.atttypmod)::text
         FROM pg_catalog.pg_attribute a
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = 'c2gm' AND c.relname = 'activity_events'
           AND a.attnum > 0 AND NOT a.attisdropped
         ORDER BY a.attnum",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let expected = vec![
        ("event_id", "c2gm.entity_id"),
        ("principal_id", "c2gm.entity_id"),
        ("kind", "text"),
        ("purpose", "text"),
        ("skill", "text"),
        ("theme", "c2gm.entity_id"),
        ("depth", "text"),
        ("run_id", "c2gm.entity_id"),
        ("exercise_version_id", "c2gm.entity_id"),
        ("settings_version_id", "c2gm.entity_id"),
        ("started_at", "timestamp with time zone"),
        ("duration_ms", "integer"),
        ("capped", "boolean"),
        ("created_at", "timestamp with time zone"),
    ];
    let actual: Vec<(&str, &str)> = columns
        .iter()
        .map(|(_, n, t)| (n.as_str(), t.as_str()))
        .collect();
    assert_eq!(actual, expected);

    // Every non-ID string column must carry a closed enum IN (...) check constraint, and zero JSON/JSONB columns may exist.
    for (attnum, name, ty) in &columns {
        assert!(!ty.contains("json"), "unexpected JSON column {name}: {ty}");
        if matches!(ty.as_str(), "text" | "character varying" | "character") {
            let has_enum_check: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT FROM pg_catalog.pg_constraint con
                   JOIN pg_catalog.pg_class rel ON rel.oid = con.conrelid
                   JOIN pg_catalog.pg_namespace n ON n.oid = rel.relnamespace
                   WHERE n.nspname = 'c2gm' AND rel.relname = 'activity_events'
                     AND con.contype = 'c'
                     AND $1 = ANY(con.conkey)
                     AND pg_catalog.pg_get_constraintdef(con.oid) LIKE '%ANY (ARRAY[%'
                 )",
            )
            .bind(attnum)
            .fetch_one(&pool)
            .await
            .unwrap();
            assert!(
                has_enum_check,
                "unconstrained text column {name} is forbidden in c2gm.activity_events"
            );
        }
    }
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn activity_events_record_every_resolution_path_caps_replays_and_exposure_start() {
    let (pool, _, db_name) = isolated_db("activity_paths").await;
    seed_base(&pool).await;
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();

    // Cover every ResolutionOutcome path currently in c2gm.resolutions.
    for (run_id, outcome, kind, status, flawed, helped, use_exposure_start, over_cap) in [
        (
            "act-init-ok",
            ResolutionOutcome::InitialSuccess,
            "SUBMISSION",
            Some("COMPLETE"),
            false,
            false,
            true,
            false,
        ),
        (
            "act-init-assist",
            ResolutionOutcome::InitialAssistedSuccess,
            "SUBMISSION",
            Some("COMPLETE"),
            false,
            true,
            false,
            true,
        ),
        (
            "act-unassisted",
            ResolutionOutcome::UnassistedCorrection,
            "SUBMISSION",
            Some("COMPLETE"),
            true,
            false,
            false,
            false,
        ),
        (
            "act-assisted-sub",
            ResolutionOutcome::AssistedCorrection,
            "SUBMISSION",
            Some("COMPLETE"),
            true,
            true,
            false,
            false,
        ),
        (
            "act-assisted-ch",
            ResolutionOutcome::AssistedCorrection,
            "CHALLENGES",
            Some("COMPLETE"),
            true,
            true,
            true,
            false,
        ),
        (
            "act-giveup",
            ResolutionOutcome::GivenUp,
            "GIVE_UP",
            None,
            false,
            false,
            true,
            false,
        ),
        (
            "act-policy-closed",
            ResolutionOutcome::ClosedWithoutCorrection,
            "REVIEW_POLICY",
            Some("COMPLETE"),
            true,
            false,
            false,
            false,
        ),
        (
            "act-policy-unassessed",
            ResolutionOutcome::ClosedNotAssessed,
            "REVIEW_POLICY",
            Some("PARTIAL"),
            false,
            false,
            false,
            false,
        ),
        (
            "act-abandoned",
            ResolutionOutcome::Abandoned,
            "EXPIRY",
            Some("PARTIAL"),
            false,
            false,
            true,
            true,
        ),
    ] {
        let drill = if outcome == ResolutionOutcome::InitialAssistedSuccess {
            "ASSISTED_EVAL_BAR"
        } else {
            "MIXED"
        };
        let policy = if kind == "REVIEW_POLICY" {
            "IMMEDIATE"
        } else {
            "STAGED"
        };
        sqlx::query(
            "INSERT INTO c2gm.runs(
                 run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
                 purpose,review_policy,counts_toward_mastery,created_at
             ) VALUES(
                 $1,$2,'act-pos','act-ex-v1','STANDARD',$5,'FIRST_EXPOSURE',
                 'PRACTICE',$3,true,
                 CASE WHEN $4 THEN clock_timestamp() - interval '3 hours' ELSE clock_timestamp() - interval '2 seconds' END
             )",
        )
        .bind(run_id)
        .bind(OWNER)
        .bind(policy)
        .bind(!use_exposure_start && over_cap)
        .bind(drill)
        .execute(&pool)
        .await
        .unwrap();

        if use_exposure_start {
            sqlx::query(
                "INSERT INTO c2gm.exposures(principal_id,position_key,source,run_id,purpose,shown_at)
                 SELECT principal_id, position_key, 'RUN', $1, 'PRACTICE',
                        CASE WHEN $2 THEN clock_timestamp() - interval '2 hours' ELSE clock_timestamp() - interval '15 seconds' END
                 FROM c2gm.runs JOIN c2gm.positions USING(position_id)
                 WHERE run_id=$1",
            )
            .bind(run_id)
            .bind(over_cap)
            .execute(&pool)
            .await
            .unwrap();
        }

        let initial_sub = format!("{run_id}-s1");
        let initial_audit = format!("{run_id}-a1");
        if let Some(st) = status {
            submit_and_audit(
                &pool,
                &repo,
                AuditSeed {
                    run_id,
                    drill,
                    sub_id: &initial_sub,
                    audit_id: &initial_audit,
                    status: st,
                    flawed,
                    previous_submission_id: None,
                },
            )
            .await;
        }
        if helped {
            let (tier, sub_ref): (&str, Option<&str>) =
                if outcome == ResolutionOutcome::InitialAssistedSuccess {
                    ("EVAL_BAR", None)
                } else {
                    ("PINPOINT", Some(initial_sub.as_str()))
                };
            sqlx::query(
                "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
                 VALUES($1,$2,$3,$4,$5)",
            )
            .bind(format!("{run_id}-help"))
            .bind(run_id)
            .bind(sub_ref)
            .bind(format!("{run_id}-help-key"))
            .bind(tier)
            .execute(&pool)
            .await
            .unwrap();
        }

        // Unresolved run must have 0 events and reject direct ITEM_ATTEMPT writes.
        let mut bad_tx = pool.begin().await.unwrap();
        let bad = record(
            &mut bad_tx,
            &ActivityEventInput {
                principal_id: OWNER,
                kind: ActivityKind::ItemAttempt,
                purpose: Some("PRACTICE"),
                skill: Some("CALCULATION"),
                theme: Some("pin-fork"),
                depth: Some("DEEP_ANALYSIS"),
                run_id: Some(run_id),
                exercise_version_id: Some("act-ex-v1"),
                settings_version_id: "foundation-provisional-3",
                started_at: "2026-11-25T00:00:00Z",
                duration_ms: 1000,
                capped: false,
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(
            bad,
            StorageError::Invalid("INVALID_ACTIVITY_EVENT")
        ));
        bad_tx.rollback().await.unwrap();

        let (final_sub, final_audit, challenge_ids) = match kind {
            "SUBMISSION" if flawed => {
                let s2 = format!("{run_id}-s2");
                let a2 = format!("{run_id}-a2");
                submit_and_audit(
                    &pool,
                    &repo,
                    AuditSeed {
                        run_id,
                        drill,
                        sub_id: &s2,
                        audit_id: &a2,
                        status: "COMPLETE",
                        flawed: false,
                        previous_submission_id: Some(&initial_sub),
                    },
                )
                .await;
                (Some(s2), Some(a2), Vec::new())
            }
            "CHALLENGES" => {
                let ch_id = format!("{run_id}-ch1");
                sqlx::query(
                    "INSERT INTO c2gm.challenges(challenge_id,run_id,source_audit_id,fault_ids,legal_ancestor_fen)
                     VALUES($1,$2,$3,'[\"f1\"]'::jsonb,$4)",
                )
                .bind(&ch_id)
                .bind(run_id)
                .bind(&initial_audit)
                .bind(ROOT)
                .execute(&pool)
                .await
                .unwrap();
                let att_id: String = sqlx::query_scalar(
                    "INSERT INTO c2gm.challenge_attempts(attempt_id,challenge_id,moves)
                     VALUES($1,$2,'[\"e2e4\"]') RETURNING attempt_id::text",
                )
                .bind(format!("{run_id}-att1"))
                .bind(&ch_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                sqlx::query(
                    "INSERT INTO c2gm.challenge_verifications(verification_id,challenge_id,accepted_attempt_id,manifest_sha256,remaining_fault_ids,evidence)
                     VALUES($1,$2,$3,$4,'[]','{}')",
                )
                .bind(format!("{run_id}-cv1"))
                .bind(&ch_id)
                .bind(&att_id)
                .bind(MANIFEST)
                .execute(&pool)
                .await
                .unwrap();
                (Some(initial_sub.clone()), None, vec![ch_id])
            }
            "SUBMISSION" => (
                Some(initial_sub.clone()),
                Some(initial_audit.clone()),
                Vec::new(),
            ),
            "REVIEW_POLICY" => (
                Some(initial_sub.clone()),
                Some(initial_audit.clone()),
                Vec::new(),
            ),
            "GIVE_UP" => (None, None, Vec::new()),
            "EXPIRY" => (Some(initial_sub.clone()), None, Vec::new()),
            _ => unreachable!(),
        };

        let verification = match kind {
            "SUBMISSION" => ResolutionVerification::Submission {
                audit_id: final_audit.as_deref().unwrap(),
            },
            "CHALLENGES" => ResolutionVerification::Challenges {
                challenge_ids: &challenge_ids,
            },
            "GIVE_UP" => ResolutionVerification::GiveUp,
            "REVIEW_POLICY" => ResolutionVerification::ReviewPolicy {
                audit_id: final_audit.as_deref(),
            },
            "EXPIRY" => ResolutionVerification::Expiry,
            _ => unreachable!(),
        };
        let input = ResolutionInput {
            run_id,
            initial_submission_id: status.map(|_| initial_sub.as_str()),
            initial_audit_id: (status == Some("COMPLETE")).then_some(initial_audit.as_str()),
            final_submission_id: final_sub.as_deref(),
            outcome,
            verification,
        };

        let mut tx = pool.begin().await.unwrap();
        insert_resolution(&mut tx, &input).await.unwrap();
        tx.commit().await.unwrap();

        let row = sqlx::query(
            "SELECT kind, purpose, skill, theme::text, depth, exercise_version_id::text,
                    settings_version_id::text, duration_ms, capped,
                    started_at = COALESCE(
                      (SELECT shown_at FROM c2gm.exposures e WHERE e.run_id = a.run_id AND e.source = 'RUN'),
                      (SELECT created_at FROM c2gm.runs r WHERE r.run_id = a.run_id)
                    ) AS matches_expected_start
             FROM c2gm.activity_events a
             WHERE a.run_id = $1",
        )
        .bind(run_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(row.get::<String, _>("kind"), "ITEM_ATTEMPT");
        assert_eq!(
            row.get::<Option<String>, _>("purpose").as_deref(),
            Some("PRACTICE")
        );
        assert_eq!(
            row.get::<Option<String>, _>("skill").as_deref(),
            Some("CALCULATION")
        );
        assert_eq!(
            row.get::<Option<String>, _>("theme").as_deref(),
            Some("pin-fork")
        );
        assert_eq!(
            row.get::<Option<String>, _>("depth").as_deref(),
            Some("DEEP_ANALYSIS")
        );
        assert_eq!(
            row.get::<Option<String>, _>("exercise_version_id")
                .as_deref(),
            Some("act-ex-v1")
        );
        assert_eq!(
            row.get::<String, _>("settings_version_id"),
            "foundation-provisional-3"
        );
        assert!(row.get::<bool, _>("matches_expected_start"), "{run_id}");
        if over_cap {
            assert_eq!(row.get::<i32, _>("duration_ms"), 3_600_000, "{run_id}");
            assert!(row.get::<bool, _>("capped"), "{run_id}");
        } else {
            assert!(row.get::<i32, _>("duration_ms") < 3_600_000, "{run_id}");
            assert!(!row.get::<bool, _>("capped"), "{run_id}");
        }

        // Duplicate resolution/replay writes no second activity row.
        let mut replay_tx = pool.begin().await.unwrap();
        assert!(matches!(
            insert_resolution(&mut replay_tx, &input).await,
            Err(StorageError::Conflict)
        ));
        replay_tx.rollback().await.unwrap();

        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM c2gm.activity_events WHERE run_id=$1")
                .bind(run_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 1);
    }

    // Immutability check on c2gm.activity_events.
    let update = sqlx::query("UPDATE c2gm.activity_events SET duration_ms = 0")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        update.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn activity_replay_command_and_abandoned_idle_run_record_single_event() {
    let (pool, _, db_name) = isolated_db("activity_replay_cmd").await;
    seed_base(&pool).await;

    // Unresolved run has zero events.
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery,created_at)
         VALUES('act-live-open',$1,'act-pos','act-ex-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true,clock_timestamp() - interval '20 days')",
    )
    .bind(OWNER)
    .execute(&pool)
    .await
    .unwrap();
    let open_events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.activity_events WHERE run_id='act-live-open'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(open_events, 0);

    // Pre-commit give-up replay via HTTP creates 1 activity event and never duplicates.
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let guest = repo.create_guest(30).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery,created_at)
         VALUES('act-live-guest',$1,'act-pos','act-ex-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true,clock_timestamp() - interval '2 minutes')",
    )
    .bind(&guest.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        guest: GuestConfig::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });
    let give_up_req = |secret: &str| {
        Request::builder()
            .method(Method::POST)
            .uri("/api/runs/act-live-guest/give-up")
            .header(header::AUTHORIZATION, format!("Bearer {secret}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"commandKey":"k-give-1"}).to_string()))
            .unwrap()
    };
    let res1 = app
        .clone()
        .oneshot(give_up_req(&guest.secret))
        .await
        .unwrap();
    assert_eq!(res1.status(), StatusCode::OK);
    let body1 = res1.into_body().collect().await.unwrap().to_bytes();
    let res2 = app
        .clone()
        .oneshot(give_up_req(&guest.secret))
        .await
        .unwrap();
    assert_eq!(res2.status(), StatusCode::OK);
    let body2 = res2.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body1, body2);
    let after_replay: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.activity_events WHERE run_id='act-live-guest'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(after_replay, 1);

    // Real idle abandon sweep closes an old attempted run and caps activity duration.
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery,created_at)
         VALUES('act-idle-run',$1,'act-pos','act-ex-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true,clock_timestamp() - interval '15 days')",
    )
    .bind(OWNER)
    .execute(&pool)
    .await
    .unwrap();
    submit_and_audit(
        &pool,
        &repo,
        AuditSeed {
            run_id: "act-idle-run",
            drill: "MIXED",
            sub_id: "act-idle-s1",
            audit_id: "act-idle-a1",
            status: "COMPLETE",
            flawed: true,
            previous_submission_id: None,
        },
    )
    .await;
    sqlx::query("ALTER TABLE c2gm.submissions DISABLE TRIGGER immutable_evidence")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE c2gm.submissions SET created_at = clock_timestamp() - interval '15 days' WHERE submission_id='act-idle-s1'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE c2gm.submissions ENABLE TRIGGER immutable_evidence")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(close_abandoned(&pool, None, 10).await.unwrap(), 1);
    let (dur, capped): (i32, bool) = sqlx::query_as(
        "SELECT duration_ms, capped FROM c2gm.activity_events WHERE run_id='act-idle-run'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dur, 3_600_000);
    assert!(capped);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn settings_cli_cache_apply_noop_refusal_and_outcome_versioning() {
    let (pool, db_url, db_name) = isolated_db("settings_cli").await;
    seed_base(&pool).await;

    let bin = env!("CARGO_BIN_EXE_settings");
    let current_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/settings/current.json");

    // `show` outputs current baseline identifier.
    let show_out = Command::new(bin)
        .env("DATABASE_URL", &db_url)
        .arg("show")
        .output()
        .unwrap();
    assert!(show_out.status.success());
    let show_json: Value = serde_json::from_slice(&show_out.stdout).unwrap();
    assert_eq!(show_json["settingsVersionId"], "foundation-provisional-3");

    // `diff` on current.json reports unchanged; `apply` is a no-op inserting nothing.
    let diff_same = Command::new(bin)
        .env("DATABASE_URL", &db_url)
        .args(["diff", current_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(diff_same.status.success());
    assert!(String::from_utf8_lossy(&diff_same.stdout).contains("unchanged"));

    let apply_same = Command::new(bin)
        .env("DATABASE_URL", &db_url)
        .args([
            "apply",
            current_file.to_str().unwrap(),
            "--reason",
            "no change",
        ])
        .output()
        .unwrap();
    assert!(apply_same.status.success());
    let rows_before: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.settings_versions")
        .fetch_one(&pool)
        .await
        .unwrap();

    // Write temp updated & invalid settings files under std::env::temp_dir().
    let stamp = format!("{}_act_settings", std::process::id());
    let next_path = std::env::temp_dir().join(format!("{stamp}_next.json"));
    let bad_key_path = std::env::temp_dir().join(format!("{stamp}_bad_key.json"));
    let bad_range_path = std::env::temp_dir().join(format!("{stamp}_bad_range.json"));

    let mut next_json: Value =
        serde_json::from_str(&std::fs::read_to_string(&current_file).unwrap()).unwrap();
    next_json["activityMaxMs"] = json!(1_800_000);
    next_json["justificationPartialAt"] = json!(0.6);
    std::fs::write(&next_path, next_json.to_string()).unwrap();

    let mut bad_key = next_json.clone();
    bad_key["rogueSetting"] = json!(42);
    std::fs::write(&bad_key_path, bad_key.to_string()).unwrap();

    let mut bad_range = next_json.clone();
    bad_range["challengeMoveLimit"] = json!(0);
    std::fs::write(&bad_range_path, bad_range.to_string()).unwrap();

    // Unknown key, out-of-range value, and empty reason must all be refused.
    for args in [
        vec![
            "apply",
            bad_key_path.to_str().unwrap(),
            "--reason",
            "bad key",
        ],
        vec![
            "apply",
            bad_range_path.to_str().unwrap(),
            "--reason",
            "bad range",
        ],
        vec!["apply", next_path.to_str().unwrap(), "--reason", "   "],
        vec!["diff", bad_key_path.to_str().unwrap()],
    ] {
        let out = Command::new(bin)
            .env("DATABASE_URL", &db_url)
            .args(&args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?} must be refused");
    }
    let rows_after_refusals: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.settings_versions")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(rows_after_refusals, rows_before);

    // Record outcome BEFORE applying settings change.
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    for run in ["set-r1", "set-r2"] {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery)
             VALUES($1,$2,'act-pos','act-ex-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','IMMEDIATE',false)",
        )
        .bind(run)
        .bind(OWNER)
        .execute(&pool)
        .await
        .unwrap();
    }
    submit_and_audit(
        &pool,
        &repo,
        AuditSeed {
            run_id: "set-r1",
            drill: "MIXED",
            sub_id: "set-s1",
            audit_id: "set-a1",
            status: "COMPLETE",
            flawed: false,
            previous_submission_id: None,
        },
    )
    .await;
    submit_and_audit(
        &pool,
        &repo,
        AuditSeed {
            run_id: "set-r2",
            drill: "MIXED",
            sub_id: "set-s2",
            audit_id: "set-a2",
            status: "COMPLETE",
            flawed: false,
            previous_submission_id: None,
        },
    )
    .await;

    let mut conn = pool.acquire().await.unwrap();
    let v_before = settings::current(&mut conn).await.unwrap();
    assert_eq!(v_before.settings_version_id, "foundation-provisional-3");
    record_outcome(
        &mut conn,
        Some("set-a1"),
        &OutcomeRecord {
            submission_id: "set-s1".into(),
            decision: OutcomeLevel::Full,
            justification: Some(OutcomeLevel::Full),
            truth_source_type: TruthSourceType::Rubric,
            run_context: RunContext {
                purpose: RunPurpose::Practice,
                effective_review_policy: ReviewPolicy::Immediate,
                counts_toward_mastery: false,
            },
            exercise_version_id: Some("act-ex-v1".into()),
            settings_version_id: v_before.settings_version_id.clone(),
            evaluator_manifest_sha256: MANIFEST.into(),
            fault_families: vec![FaultFamilyOutcome {
                family: "DECISION".into(),
                status: FaultFamilyStatus::Absent,
            }],
        },
    )
    .await
    .unwrap();

    // `apply` valid change prints the new identifier and stores its reason.
    let apply_ok = Command::new(bin)
        .env("DATABASE_URL", &db_url)
        .args([
            "apply",
            next_path.to_str().unwrap(),
            "--reason",
            "Lower cap to 30m for cohort trial",
        ])
        .output()
        .unwrap();
    assert!(apply_ok.status.success());
    let new_id = String::from_utf8(apply_ok.stdout)
        .unwrap()
        .trim()
        .to_owned();
    assert!(new_id.starts_with("sv-"), "unexpected new id: {new_id}");

    // Out-of-process write is cached within TTL (~2s), then picked up after TTL expiry.
    let still_cached = settings::current(&mut conn).await.unwrap();
    assert_eq!(still_cached.settings_version_id, "foundation-provisional-3");
    tokio::time::sleep(Duration::from_millis(2200)).await;
    let v_after = settings::current(&mut conn).await.unwrap();
    assert_eq!(v_after.settings_version_id, new_id);

    // Record second outcome AFTER change; earlier outcome keeps old version, new keeps new version.
    record_outcome(
        &mut conn,
        Some("set-a2"),
        &OutcomeRecord {
            submission_id: "set-s2".into(),
            decision: OutcomeLevel::Full,
            justification: Some(OutcomeLevel::Full),
            truth_source_type: TruthSourceType::Rubric,
            run_context: RunContext {
                purpose: RunPurpose::Practice,
                effective_review_policy: ReviewPolicy::Immediate,
                counts_toward_mastery: false,
            },
            exercise_version_id: Some("act-ex-v1".into()),
            settings_version_id: v_after.settings_version_id.clone(),
            evaluator_manifest_sha256: MANIFEST.into(),
            fault_families: vec![FaultFamilyOutcome {
                family: "DECISION".into(),
                status: FaultFamilyStatus::Absent,
            }],
        },
    )
    .await
    .unwrap();

    let versions: Vec<(String, String)> = sqlx::query_as(
        "SELECT submission_id::text, settings_version_id::text
         FROM c2gm.outcome_records WHERE submission_id IN ('set-s1','set-s2')
         ORDER BY submission_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        versions,
        vec![
            ("set-s1".into(), "foundation-provisional-3".into()),
            ("set-s2".into(), new_id.clone()),
        ]
    );
    let stored_reason: Option<String> = sqlx::query_scalar(
        "SELECT reason FROM c2gm.settings_versions WHERE settings_version_id=$1",
    )
    .bind(&new_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        stored_reason.as_deref(),
        Some("Lower cap to 30m for cohort trial")
    );

    // In-process apply also works and invalidates cache immediately without sleeping.
    let mut third_spec = SettingsSpec::parse_json_str(&next_json.to_string()).unwrap();
    third_spec.challenge_move_limit = 40;
    let ApplyOutcome::Inserted {
        settings_version_id: third_id,
    } = settings::apply(&mut conn, &third_spec, "Increase challenge move limit")
        .await
        .unwrap()
    else {
        panic!("expected inserted third version");
    };
    let immediate = settings::current(&mut conn).await.unwrap();
    assert_eq!(immediate.settings_version_id, third_id);

    drop(conn);
    let _ = std::fs::remove_file(next_path);
    let _ = std::fs::remove_file(bad_key_path);
    let _ = std::fs::remove_file(bad_range_path);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn activity_upgrade_preserves_historical_resolutions_and_adds_settings_row() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let db_name = format!("c2gm_act_upgrade_{}", std::process::id());
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db_name}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;

    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(&db_name))
        .await
        .unwrap();
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let pre_30 = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 30)
            .cloned()
            .collect(),
    );
    pre_30.run(&pool).await.unwrap();
    seed_base(&pool).await;

    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery)
         VALUES('pre30-run',$1,'act-pos','act-ex-v1','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(OWNER)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.resolutions(run_id,outcome,verification_kind) VALUES('pre30-run','GIVEN_UP','GIVE_UP')",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate(&pool).await.unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let current = settings::current(&mut conn).await.unwrap();
    assert_eq!(current.settings_version_id, "foundation-provisional-3");
    let pre30_outcome: String =
        sqlx::query_scalar("SELECT outcome FROM c2gm.resolutions WHERE run_id='pre30-run'")
            .fetch_one(&pool)
            .await
            .unwrap();
    drop(conn);
    assert_eq!(pre30_outcome, "GIVEN_UP");
    drop_db(pool, &db_name).await;
}
