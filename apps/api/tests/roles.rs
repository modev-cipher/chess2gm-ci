use std::collections::BTreeMap;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    budget::{BudgetFeature, try_spend_pool},
    router,
    storage::{Repository, migrate},
};
use chess2gm_contracts::{ReplayRequest, canonical::snapshot_bytes, worker::work_input_sha256};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Row, postgres::PgPoolOptions};
use tower::ServiceExt;
use url::Url;

const TEST_MANIFEST_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .expect("DATABASE_URL is required for PostgreSQL role integration tests")
}

fn rand_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("getrandom");
    let mut out = String::with_capacity(bytes * 2);
    for byte in buf {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn url_for_database_and_role(base: &str, db_name: &str, role: Option<(&str, &str)>) -> String {
    let mut url = Url::parse(base).expect("valid DATABASE_URL");
    url.set_path(&format!("/{db_name}"));
    if let Some((user, password)) = role {
        url.set_username(user).expect("valid role username");
        url.set_password(Some(password))
            .expect("valid role password");
    }
    url.to_string()
}

struct IsolatedRoleDb {
    admin_url: String,
    db_name: String,
    owner_pool: PgPool,
    created_roles: Vec<String>,
}

impl IsolatedRoleDb {
    async fn create(prefix: &str) -> Self {
        let admin_url = database_url();
        let admin = PgPoolOptions::new()
            .max_connections(2)
            .connect(&admin_url)
            .await
            .expect("connect admin pool");

        let db_name = format!("{prefix}_{}", rand_hex(6));
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE \"{db_name}\"")))
            .execute(&admin)
            .await
            .expect("create isolated test database");
        admin.close().await;

        let owner_url = url_for_database_and_role(&admin_url, &db_name, None);
        let owner_pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&owner_url)
            .await
            .expect("connect isolated owner pool");
        migrate(&owner_pool).await.expect("run migrations");

        Self {
            admin_url,
            db_name,
            owner_pool,
            created_roles: Vec::new(),
        }
    }

    async fn create_login_pool(&mut self, service_role: &str, max_conns: u32) -> PgPool {
        let role_name = format!("c2gm_test_{service_role}_{}", rand_hex(5));
        let password = rand_hex(16);

        sqlx::query(AssertSqlSafe(format!(
            "CREATE ROLE \"{role_name}\" LOGIN PASSWORD '{password}' INHERIT"
        )))
        .execute(&self.owner_pool)
        .await
        .expect("create temporary test login role");

        sqlx::query(AssertSqlSafe(format!(
            "GRANT {service_role} TO \"{role_name}\""
        )))
        .execute(&self.owner_pool)
        .await
        .expect("grant service role to temporary login role");

        sqlx::query(AssertSqlSafe(format!(
            "GRANT CONNECT ON DATABASE \"{}\" TO \"{role_name}\"",
            self.db_name
        )))
        .execute(&self.owner_pool)
        .await
        .expect("grant CONNECT on isolated database");

        self.created_roles.push(role_name.clone());

        let role_url = url_for_database_and_role(
            &self.admin_url,
            &self.db_name,
            Some((&role_name, &password)),
        );
        PgPoolOptions::new()
            .max_connections(max_conns)
            .connect(&role_url)
            .await
            .expect("connect as non-owner service role")
    }

    async fn teardown(self) {
        self.owner_pool.close().await;
        let admin = PgPoolOptions::new()
            .max_connections(2)
            .connect(&self.admin_url)
            .await
            .expect("reconnect admin pool");

        sqlx::query(AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
            self.db_name
        )))
        .execute(&admin)
        .await
        .expect("drop isolated test database");

        for role in &self.created_roles {
            sqlx::query(AssertSqlSafe(format!("DROP ROLE IF EXISTS \"{role}\"")))
                .execute(&admin)
                .await
                .expect("drop temporary test login role");
        }
        admin.close().await;
    }
}

fn sha256_work(descriptor: &Value) -> String {
    work_input_sha256(&descriptor.to_string()).expect("canonical descriptor")
}

fn build_snapshot(run_id: &str, position_id: &str, mode: &str, lifecycle: &str) -> String {
    let cur_fen = replay(&ReplayRequest {
        root_fen: START_FEN.to_owned(),
        moves: vec!["e2e4".to_owned()],
    })
    .expect("legal replay")
    .last_legal_fen;
    let committed = if lifecycle == "SUBMITTED" {
        Value::String("n1".to_owned())
    } else {
        Value::Null
    };
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": position_id,
        "mode": mode,
        "lifecycle": lifecycle,
        "rootFen": START_FEN,
        "drill": "MIXED",
        "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" },
        "elapsedMs": 1200,
        "candidateIds": ["n1"],
        "committedNodeId": committed,
        "question": null,
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": mode,
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": START_FEN,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": ["n1"],
                "enteredAtMs": 0,
                "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1",
                "parentId": "root",
                "ply": 1,
                "mode": mode,
                "move": "e2e4",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": cur_fen,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 500,
                "input": "DRAG"
            }
        }
    })
    .to_string()
}

async fn seed_core_fixture(owner: &PgPool) {
    let pos_key = position_key(START_FEN).expect("position_key");
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, '{\"v\":1}'::jsonb)
         ON CONFLICT DO NOTHING",
    )
    .bind(TEST_MANIFEST_SHA)
    .execute(owner)
    .await
    .expect("seed manifest");

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES($1, $2, $3, '{\"source\":\"SYNTHETIC\"}'::jsonb, 'SYNTHETIC', $4)
         ON CONFLICT DO NOTHING",
    )
    .bind("pos-role-1")
    .bind(START_FEN)
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
    .bind(&pos_key)
    .execute(owner)
    .await
    .expect("seed position");

    sqlx::query(
        "INSERT INTO c2gm.principals(principal_id, kind, expires_at)
         VALUES('prin-deny-1', 'GUEST', clock_timestamp() + interval '7 days')
         ON CONFLICT DO NOTHING",
    )
    .execute(owner)
    .await
    .expect("seed principal");

    sqlx::query(
        "INSERT INTO c2gm.runs(run_id, principal_id, position_id, exercise_version_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery)
         VALUES('run-deny-1', 'prin-deny-1', 'pos-role-1', NULL, 'STANDARD', 'MIXED', 'FIRST_EXPOSURE', 'PRACTICE', 'DEFERRED', false)
         ON CONFLICT DO NOTHING",
    )
    .execute(owner)
    .await
    .expect("seed run");

    let draft_snap: Value = serde_json::from_str(&build_snapshot(
        "run-deny-1",
        "pos-role-1",
        "STANDARD",
        "DRAFT",
    ))
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.drafts(draft_id, run_id, revision, snapshot)
         VALUES('draft-deny-1', 'run-deny-1', 1, $1)
         ON CONFLICT DO NOTHING",
    )
    .bind(draft_snap)
    .execute(owner)
    .await
    .expect("seed draft");

    let sub_str = build_snapshot("run-deny-1", "pos-role-1", "STANDARD", "SUBMITTED");
    let (sub_json, canon, sub_sha) = snapshot_bytes(&sub_str).expect("canonical snapshot");

    let mut tx = owner.begin().await.expect("begin submission seed tx");
    sqlx::query(
        "INSERT INTO c2gm.submissions(submission_id, run_id, principal_id, mode, attempt_index, initial_submission_id, previous_submission_id, idempotency_key, manifest_sha256, snapshot, canonical_bytes, snapshot_sha256)
         VALUES('sub-deny-1', 'run-deny-1', 'prin-deny-1', 'STANDARD', 1, 'sub-deny-1', NULL, 'idem-deny-1', $1, $2, $3, $4)",
    )
    .bind(TEST_MANIFEST_SHA)
    .bind(sub_json)
    .bind(&canon)
    .bind(&sub_sha)
    .execute(&mut *tx)
    .await
    .expect("seed submission");

    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, kind, state)
         VALUES('job-deny-1', 'sub-deny-1', $1, $2, 'INITIAL', 'QUEUED')",
    )
    .bind(TEST_MANIFEST_SHA)
    .bind(&sub_sha)
    .execute(&mut *tx)
    .await
    .expect("seed audit job");
    tx.commit().await.expect("commit submission seed tx");
}

async fn api_request(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let payload = if let Some(json_body) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(json_body.to_string())
    } else {
        Body::empty()
    };
    let response = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, parsed)
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn c2gm_roles_and_catalog_invariants() {
    let db = IsolatedRoleDb::create("roles_catalog").await;
    let owner = &db.owner_pool;

    // Every function/procedure in schema c2gm has an explicit pinned search_path
    // containing pg_catalog, c2gm, and pg_temp.
    let unpinned: Vec<String> = sqlx::query_scalar(
        "SELECT format('%s(%s)', p.proname, pg_catalog.pg_get_function_identity_arguments(p.oid))
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = 'c2gm'
           AND p.prokind IN ('f', 'p')
           AND NOT COALESCE(
             EXISTS (
               SELECT 1
               FROM unnest(p.proconfig) cfg
               WHERE cfg = 'search_path=pg_catalog, c2gm, pg_temp'
             ),
             false
           )",
    )
    .fetch_all(owner)
    .await
    .unwrap();
    assert!(
        unpinned.is_empty(),
        "every function in c2gm must pin search_path, unpinned: {unpinned:?}"
    );

    // Neither c2gm_api, c2gm_worker, c2gm_maintenance, nor c2gm_fn_owner owns any relation
    // in c2gm or holds pg_database_owner membership.
    for role in [
        "c2gm_api",
        "c2gm_worker",
        "c2gm_maintenance",
        "c2gm_fn_owner",
    ] {
        let owned: i64 = sqlx::query_scalar(
            "SELECT count(*)
             FROM pg_catalog.pg_class c
             JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
             JOIN pg_catalog.pg_roles r ON r.oid = c.relowner
             WHERE n.nspname = 'c2gm' AND r.rolname = $1",
        )
        .bind(role)
        .fetch_one(owner)
        .await
        .unwrap();
        assert_eq!(owned, 0, "{role} must not own any relation in c2gm");

        let is_db_owner: bool = sqlx::query_scalar(
            "SELECT pg_catalog.pg_has_role($1, 'pg_database_owner', 'MEMBER')
                 OR pg_catalog.pg_has_role($1, 'pg_database_owner', 'USAGE')",
        )
        .bind(role)
        .fetch_one(owner)
        .await
        .unwrap();
        assert!(
            !is_db_owner,
            "{role} must never inherit or be a member of pg_database_owner"
        );

        let can_create_in_schema: bool =
            sqlx::query_scalar("SELECT pg_catalog.has_schema_privilege($1, 'c2gm', 'CREATE')")
                .bind(role)
                .fetch_one(owner)
                .await
                .unwrap();
        assert!(
            !can_create_in_schema,
            "{role} must not have CREATE privilege on schema c2gm"
        );
    }

    // PUBLIC has no USAGE/CREATE on schema c2gm, no table/sequence grants, and no EXECUTE on c2gm routines.
    let public_schema_priv: bool = sqlx::query_scalar(
        "SELECT pg_catalog.has_schema_privilege('public', 'c2gm', 'USAGE')
             OR pg_catalog.has_schema_privilege('public', 'c2gm', 'CREATE')",
    )
    .fetch_one(owner)
    .await
    .unwrap();
    assert!(
        !public_schema_priv,
        "PUBLIC must have zero privileges on schema c2gm"
    );

    let public_fn_exec: Vec<String> = sqlx::query_scalar(
        "SELECT p.proname::text
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = 'c2gm'
           AND pg_catalog.has_function_privilege('public', p.oid, 'EXECUTE')",
    )
    .fetch_all(owner)
    .await
    .unwrap();
    assert!(
        public_fn_exec.is_empty(),
        "PUBLIC must not have EXECUTE on c2gm functions: {public_fn_exec:?}"
    );

    let public_table_privs: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM information_schema.role_table_grants
         WHERE grantee = 'PUBLIC' AND table_schema = 'c2gm'",
    )
    .fetch_one(owner)
    .await
    .unwrap();
    assert_eq!(
        public_table_privs, 0,
        "PUBLIC must have no table grants in c2gm"
    );

    // Trigger functions must not be executable by service roles, and immutable_evidence() must stay SECURITY INVOKER.
    for service_role in ["c2gm_api", "c2gm_worker", "c2gm_maintenance"] {
        let trigger_exec: Vec<String> = sqlx::query_scalar(
            "SELECT p.proname::text
             FROM pg_catalog.pg_proc p
             JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
             WHERE n.nspname = 'c2gm'
               AND p.prorettype = 'pg_catalog.trigger'::regtype
               AND pg_catalog.has_function_privilege($1, p.oid, 'EXECUTE')",
        )
        .bind(service_role)
        .fetch_all(owner)
        .await
        .unwrap();
        assert!(
            trigger_exec.is_empty(),
            "{service_role} must not have EXECUTE on triggers: {trigger_exec:?}"
        );
    }

    let immut_secdef: bool = sqlx::query_scalar(
        "SELECT p.prosecdef
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = 'c2gm' AND p.proname = 'immutable_evidence'",
    )
    .fetch_one(owner)
    .await
    .unwrap();
    assert!(
        !immut_secdef,
        "immutable_evidence() must remain SECURITY INVOKER so pg_database_owner checks the real caller"
    );

    // Hardened mutation functions are owned by c2gm_fn_owner and marked SECURITY DEFINER.
    let mut expected_callers: BTreeMap<&str, (&[&str], &[&str])> = BTreeMap::new();
    expected_callers.insert("claim_job", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("heartbeat_job", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("defer_job_for_budget", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("record_work", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("seal_plan", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("finish_audit", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("end_exhausted_job", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("cancel_inactive_jobs", (&["c2gm_worker"], &["c2gm_api"]));
    expected_callers.insert("complete_inline_audit", (&["c2gm_api"], &["c2gm_worker"]));
    expected_callers.insert("promote_guest", (&["c2gm_api"], &["c2gm_worker"]));
    expected_callers.insert("claim_guest", (&["c2gm_api"], &["c2gm_worker"]));
    expected_callers.insert("consume_rate_limit", (&["c2gm_api"], &["c2gm_worker"]));
    expected_callers.insert(
        "cancel_job",
        (&["c2gm_api", "c2gm_maintenance"], &["c2gm_worker"]),
    );

    for (fn_name, (allowed, denied)) in expected_callers {
        let row = sqlx::query(
            "SELECT p.oid, p.prosecdef, r.rolname AS owner
             FROM pg_catalog.pg_proc p
             JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
             JOIN pg_catalog.pg_roles r ON r.oid = p.proowner
             WHERE n.nspname = 'c2gm' AND p.proname = $1",
        )
        .bind(fn_name)
        .fetch_one(owner)
        .await
        .unwrap_or_else(|e| panic!("missing function {fn_name}: {e}"));
        let oid: sqlx::postgres::types::Oid = row.get("oid");
        let prosecdef: bool = row.get("prosecdef");
        let fn_owner: String = row.get("owner");
        assert!(prosecdef, "{fn_name} must be SECURITY DEFINER");
        assert_eq!(fn_owner, "c2gm_fn_owner", "{fn_name} owner mismatch");

        for role in allowed {
            let can: bool =
                sqlx::query_scalar("SELECT pg_catalog.has_function_privilege($1, $2, 'EXECUTE')")
                    .bind(*role)
                    .bind(oid)
                    .fetch_one(owner)
                    .await
                    .unwrap();
            assert!(can, "{role} should have EXECUTE on {fn_name}");
        }
        for role in denied {
            let can: bool =
                sqlx::query_scalar("SELECT pg_catalog.has_function_privilege($1, $2, 'EXECUTE')")
                    .bind(*role)
                    .bind(oid)
                    .fetch_one(owner)
                    .await
                    .unwrap();
            assert!(!can, "{role} must NOT have EXECUTE on {fn_name}");
        }
    }

    db.teardown().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn c2gm_roles_deny_unauthorized_ddl_dml_and_rpc() {
    let mut db = IsolatedRoleDb::create("roles_deny").await;
    seed_core_fixture(&db.owner_pool).await;

    // Create an ungranted future table after 0047_service_roles to prove fail-closed behavior.
    sqlx::query("CREATE TABLE c2gm.future_ungranted_test(id int PRIMARY KEY)")
        .execute(&db.owner_pool)
        .await
        .expect("create ungranted future table");
    sqlx::query("INSERT INTO c2gm.future_ungranted_test(id) VALUES(1)")
        .execute(&db.owner_pool)
        .await
        .expect("seed ungranted future table");

    let api_pool = db.create_login_pool("c2gm_api", 2).await;
    let worker_pool = db.create_login_pool("c2gm_worker", 2).await;

    // --- c2gm_api denials ---
    assert!(
        sqlx::query("CREATE TABLE c2gm.evil_api(id int)")
            .execute(&api_pool)
            .await
            .is_err(),
        "c2gm_api must not create tables in c2gm"
    );

    for stmt in [
        "UPDATE c2gm.submissions SET attempt_index = 2 WHERE submission_id = 'sub-deny-1'",
        "DELETE FROM c2gm.submissions WHERE submission_id = 'sub-deny-1'",
        "UPDATE c2gm.audits SET status = 'FAILED'",
        "DELETE FROM c2gm.audits",
        "UPDATE c2gm.resolutions SET outcome = 'GIVEN_UP'",
        "DELETE FROM c2gm.resolutions",
        "UPDATE c2gm.source_game_revisions SET pgn_sha256 = 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb'",
        "DELETE FROM c2gm.source_game_revisions",
        "UPDATE c2gm.audit_jobs SET state = 'CANCELLED' WHERE job_id = 'job-deny-1'",
        "DELETE FROM c2gm.audit_jobs WHERE job_id = 'job-deny-1'",
        "DELETE FROM c2gm.drafts WHERE draft_id = 'draft-deny-1'",
        "DELETE FROM c2gm.principals WHERE principal_id = 'prin-deny-1'",
        "SELECT * FROM c2gm.claim_job('rogue-api-worker', 30)",
        "SELECT id FROM c2gm.future_ungranted_test",
        "INSERT INTO c2gm.future_ungranted_test(id) VALUES(2)",
    ] {
        assert!(
            sqlx::query(stmt).execute(&api_pool).await.is_err(),
            "c2gm_api must be denied: {stmt}"
        );
    }

    // --- c2gm_worker denials ---
    assert!(
        sqlx::query("CREATE TABLE c2gm.evil_worker(id int)")
            .execute(&worker_pool)
            .await
            .is_err(),
        "c2gm_worker must not create tables in c2gm"
    );

    for stmt in [
        "UPDATE c2gm.submissions SET attempt_index = 2 WHERE submission_id = 'sub-deny-1'",
        "DELETE FROM c2gm.submissions WHERE submission_id = 'sub-deny-1'",
        "UPDATE c2gm.audits SET status = 'FAILED'",
        "DELETE FROM c2gm.audits",
        "UPDATE c2gm.resolutions SET outcome = 'GIVEN_UP'",
        "DELETE FROM c2gm.resolutions",
        "UPDATE c2gm.source_game_revisions SET pgn_sha256 = 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb'",
        "DELETE FROM c2gm.source_game_revisions",
        "UPDATE c2gm.audit_jobs SET state = 'COMPLETE' WHERE job_id = 'job-deny-1'",
        "DELETE FROM c2gm.audit_jobs WHERE job_id = 'job-deny-1'",
        "DELETE FROM c2gm.drafts WHERE draft_id = 'draft-deny-1'",
        "DELETE FROM c2gm.principals WHERE principal_id = 'prin-deny-1'",
        "DELETE FROM c2gm.review_schedule",
        "SELECT * FROM c2gm.consume_rate_limit('k', 'b', 60, 10)",
        "SELECT c2gm.cancel_job('job-deny-1', 'prin-deny-1')",
        "SELECT id FROM c2gm.future_ungranted_test",
        "INSERT INTO c2gm.future_ungranted_test(id) VALUES(3)",
    ] {
        assert!(
            sqlx::query(stmt).execute(&worker_pool).await.is_err(),
            "c2gm_worker must be denied: {stmt}"
        );
    }

    // --- c2gm_maintenance cannot create tables or delete immutable evidence ---
    let mut tx = db.owner_pool.begin().await.unwrap();
    sqlx::query("SET LOCAL ROLE c2gm_maintenance")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        sqlx::query("CREATE TABLE c2gm.evil_maint(id int)")
            .execute(&mut *tx)
            .await
            .is_err(),
        "c2gm_maintenance must not have CREATE privilege in c2gm"
    );
    tx.rollback().await.unwrap();

    let mut tx = db.owner_pool.begin().await.unwrap();
    sqlx::query("SET LOCAL ROLE c2gm_maintenance")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        sqlx::query("DELETE FROM c2gm.submissions WHERE submission_id = 'sub-deny-1'")
            .execute(&mut *tx)
            .await
            .is_err(),
        "c2gm_maintenance must not bypass immutable_evidence() on DELETE"
    );
    tx.rollback().await.unwrap();

    api_pool.close().await;
    worker_pool.close().await;
    db.teardown().await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn non_owner_api_and_worker_pools_execute_end_to_end() {
    let mut db = IsolatedRoleDb::create("roles_e2e").await;
    let pos_key = position_key(START_FEN).expect("position_key");

    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, '{\"v\":1}'::jsonb)
         ON CONFLICT DO NOTHING",
    )
    .bind(TEST_MANIFEST_SHA)
    .execute(&db.owner_pool)
    .await
    .expect("seed manifest");

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES('pos-e2e-1', $1, $2, '{\"source\":\"SYNTHETIC\"}'::jsonb, 'SYNTHETIC', $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(START_FEN)
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
    .bind(&pos_key)
    .execute(&db.owner_pool)
    .await
    .expect("seed position");

    let api_pool = db.create_login_pool("c2gm_api", 4).await;
    let worker_pool = db.create_login_pool("c2gm_worker", 4).await;

    let repo = Repository::new(api_pool.clone(), 4, 16, 128)
        .expect("build Repository")
        .with_default_manifest(TEST_MANIFEST_SHA)
        .expect("set manifest");
    let app = router(AppState {
        database: Some(api_pool.clone()),
        repository: Some(repo),
        ..AppState::default()
    });

    // 1. Create guest via HTTP backed by c2gm_api.
    let (status, guest_body) = api_request(
        &app,
        Method::POST,
        "/api/guests",
        None,
        Some(json!({"transport": "bearer"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create guest: {guest_body}");
    let bearer = guest_body["secret"]
        .as_str()
        .expect("guest bearer secret")
        .to_owned();

    // 2. Start run via HTTP backed by c2gm_api.
    let (status, run_body) = api_request(
        &app,
        Method::POST,
        "/api/runs",
        Some(&bearer),
        Some(json!({
            "commandKey": "cmd-e2e-start-1",
            "positionId": "pos-e2e-1",
            "exerciseVersionId": null,
            "mode": "STANDARD",
            "drill": "MIXED",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "start run: {run_body}");
    let run_id = run_body["runId"].as_str().expect("runId").to_owned();

    // 3. Save draft via HTTP backed by c2gm_api.
    let draft_snapshot = build_snapshot(&run_id, "pos-e2e-1", "STANDARD", "DRAFT");
    let (status, draft_body) = api_request(
        &app,
        Method::PUT,
        &format!("/api/runs/{run_id}/draft"),
        Some(&bearer),
        Some(json!({
            "commandKey": "cmd-e2e-draft-1",
            "draftId": null,
            "expectedRevision": 0,
            "snapshot": draft_snapshot
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "save draft: {draft_body}");
    let draft_revision = draft_body["revision"].as_i64().expect("draft revision");

    // 4. Declare checkpoint via HTTP backed by c2gm_api.
    let (status, ckpt_body) = api_request(
        &app,
        Method::POST,
        &format!("/api/runs/{run_id}/checkpoints"),
        Some(&bearer),
        Some(json!({
            "commandKey": "cmd-e2e-ckpt-1",
            "nodeId": "n1",
            "draftRevision": draft_revision,
            "declaredDelta": {
                "movedPieces": [{"from": "e2", "to": "e4"}],
                "removedSquares": [],
                "pawnFilesChanged": ["e"]
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "declare checkpoint: {ckpt_body}");

    // 5. Commit submission via HTTP backed by c2gm_api (queues audit job).
    let submitted_snapshot = build_snapshot(&run_id, "pos-e2e-1", "STANDARD", "SUBMITTED");
    let (status, sub_body) = api_request(
        &app,
        Method::POST,
        &format!("/api/runs/{run_id}/submissions"),
        Some(&bearer),
        Some(json!({
            "submissionId": "sub-e2e-1",
            "idempotencyKey": "idem-e2e-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": submitted_snapshot
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::ACCEPTED,
        "commit submission: {sub_body}"
    );
    let submission_id = sub_body["submissionId"]
        .as_str()
        .expect("submissionId")
        .to_owned();
    let job_id = sub_body["jobId"].as_str().expect("jobId").to_owned();

    // 6. Both service roles can meter engine budget through engine_budget.
    assert!(
        try_spend_pool(&api_pool, BudgetFeature::PlayOut, 1)
            .await
            .expect("c2gm_api budget spend")
    );
    assert!(
        try_spend_pool(&worker_pool, BudgetFeature::AuditObjective, 1)
            .await
            .expect("c2gm_worker budget spend")
    );

    // 7. Execute worker audit lifecycle exclusively through c2gm_worker role + SECURITY DEFINER RPCs.
    let worker_id = "worker-role-e2e-1";
    let claimed = sqlx::query(
        "SELECT job_id, submission_id, manifest_sha256, input_sha256, lease_token
         FROM c2gm.claim_job($1, 30)",
    )
    .bind(worker_id)
    .fetch_one(&worker_pool)
    .await
    .expect("claim_job as c2gm_worker");
    let claimed_job: String = claimed.get("job_id");
    let claimed_sub: String = claimed.get("submission_id");
    let manifest_sha: String = claimed.get("manifest_sha256");
    let input_sha: String = claimed.get("input_sha256");
    let lease_token: i64 = claimed.get("lease_token");
    assert_eq!(claimed_job, job_id);
    assert_eq!(claimed_sub, submission_id);

    let heartbeated: bool = sqlx::query_scalar("SELECT c2gm.heartbeat_job($1, $2, $3, 30)")
        .bind(&job_id)
        .bind(worker_id)
        .bind(lease_token)
        .fetch_one(&worker_pool)
        .await
        .expect("heartbeat_job as c2gm_worker");
    assert!(heartbeated);

    let unit_input = json!({"nodeId": "n1", "move": "e2e4"});
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id, job_id, coverage_key, kind, input, required)
         VALUES('wu-e2e-1', $1, 'n1-extra', 'ENTERED_NODE', $2, true)",
    )
    .bind(&job_id)
    .bind(&unit_input)
    .execute(&worker_pool)
    .await
    .expect("insert work unit as c2gm_worker");

    let required_units: Vec<(String, String, String, Value)> = sqlx::query_as(
        "SELECT work_unit_id::text, coverage_key::text, kind::text, input
         FROM c2gm.work_units
         WHERE job_id = $1 AND required
         ORDER BY work_unit_id",
    )
    .bind(&job_id)
    .fetch_all(&worker_pool)
    .await
    .expect("fetch required work units as c2gm_worker");
    assert!(!required_units.is_empty());

    let plan_sha = sha256_work(&json!({
        "jobId": job_id,
        "units": required_units.iter().map(|(id, _, _, _)| id).collect::<Vec<_>>(),
    }));
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1, $2, $3, $4)")
        .bind(&job_id)
        .bind(worker_id)
        .bind(lease_token)
        .bind(&plan_sha)
        .fetch_one(&worker_pool)
        .await
        .expect("seal_plan as c2gm_worker");
    assert!(sealed);

    for (wu_id, cov_key, kind, wu_input) in &required_units {
        let wu_sha = wu_input["workInputSha256"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| sha256_work(wu_input));
        let mut work_payload = json!({
            "jobId": job_id,
            "submissionId": submission_id,
            "inputSha256": input_sha,
            "evaluatorManifestSha256": manifest_sha,
            "workUnitId": wu_id,
            "coverageKey": cov_key,
            "workInputSha256": wu_sha,
            "leaseToken": lease_token,
            "status": "COMPLETE"
        });
        if kind == "ENTERED_NODE" || kind == "REQUIRED_REPLY" {
            work_payload["score"] = json!({"cp": 25});
        } else {
            work_payload["assessment"] = json!({});
        }
        let recorded: bool =
            sqlx::query_scalar("SELECT c2gm.record_work($1, $2, $3, 'COMPLETE', $4)")
                .bind(wu_id)
                .bind(worker_id)
                .bind(lease_token)
                .bind(&work_payload)
                .fetch_one(&worker_pool)
                .await
                .expect("record_work as c2gm_worker");
        assert!(recorded, "record_work failed for unit {wu_id} ({kind})");
    }

    let finished: bool = sqlx::query_scalar(
        "SELECT c2gm.finish_audit($1, $2, $3, 'audit-e2e-1', 'COMPLETE', '[]'::jsonb, '{\"points\":1.0}'::jsonb, '{}'::jsonb, NULL)",
    )
    .bind(&job_id)
    .bind(worker_id)
    .bind(lease_token)
    .fetch_one(&worker_pool)
    .await
    .expect("finish_audit as c2gm_worker");
    assert!(finished);

    // 8. Load review and archive via HTTP backed by c2gm_api.
    let (status, review_body) = api_request(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}/review"),
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "load review: {review_body}");

    let (status, archive_body) =
        api_request(&app, Method::GET, "/api/archive", Some(&bearer), None).await;
    assert_eq!(status, StatusCode::OK, "load archive: {archive_body}");

    api_pool.close().await;
    worker_pool.close().await;
    db.teardown().await;
}
