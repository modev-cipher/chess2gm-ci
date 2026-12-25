//! Transactional backend foundation. Callers supply a verified principal, never a payload owner.
use crate::{
    audit::planner::coverage_reservation,
    playout::opponent::{PlayOutEvaluator, PlayOutOpponent},
    review::{challenge::ChallengePositionEvaluator, controller::classify},
};
use chess2gm_contracts::{
    PositionHistory,
    canonical::{MAX_SNAPSHOT_BYTES, snapshot_bytes},
    training::{NodeLegality, SnapshotResponse, TrainingSnapshot},
};
use chess2gm_domain::{derive_legality, verify_snapshot_legality};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Row};
use std::{collections::BTreeMap, num::NonZeroU32, sync::Arc};
use tokio::sync::Semaphore;

pub mod accounts;
pub mod benchmarks;
pub mod challenges;
pub mod checkpoints;
pub mod commands;
pub mod exercises;
pub mod exposures;
pub mod immediate;
mod imports;
mod jobs;
pub mod lessons;
pub(crate) mod manifests;
pub mod outcomes;
pub mod playout;
pub mod practice;
pub mod repertoire;
pub mod resolutions;
pub mod review;
pub mod run_moves;
pub mod sessions;

const SAFE_REVISION: i64 = 9_007_199_254_740_991;
pub(crate) const LEGALITY_RULES_VERSION: &str = "cozy-chess/0.3.4+c2gm-legality/1";
const RUN_CONTEXT_QUERY: &str =
    "SELECT r.mode::text,r.drill,r.position_id::text,r.state,pg_catalog.to_jsonb(r)->>'purpose' AS purpose,p.root_fen,p.history,
            EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id=r.run_id) AS resolved
     FROM c2gm.runs r JOIN c2gm.positions p USING(position_id)
     WHERE r.run_id=$1 AND r.principal_id=$2
     FOR UPDATE OF r";

async fn check_context(
    connection: &mut PgConnection,
    row: &sqlx::postgres::PgRow,
    tree: &TrainingSnapshot,
) -> Result<(), StorageError> {
    check_run_context(connection, row, tree).await
}

pub(crate) async fn check_run_context(
    connection: &mut PgConnection,
    row: &sqlx::postgres::PgRow,
    tree: &TrainingSnapshot,
) -> Result<(), StorageError> {
    if row.get::<String, _>("mode") != tree.mode
        || row.get::<String, _>("drill") != tree.drill
        || row.get::<String, _>("position_id") != tree.position_id
        || row.get::<String, _>("root_fen") != tree.root_fen
        || row.get::<Value, _>("history")
            != serde_json::to_value(&tree.history)
                .map_err(|_| StorageError::Invalid("INVALID_HISTORY"))?
    {
        return Err(StorageError::Invalid("RUN_CONTEXT_MISMATCH"));
    }
    if let Some(response) = &tree.response {
        let answer_kind: Option<String> = sqlx::query_scalar(
            "SELECT CASE WHEN e.truth_source_type='PREPARED_LINE' THEN 'ONE_PLY' ELSE e.answer_kind END
             FROM c2gm.runs r
             LEFT JOIN c2gm.exercise_versions e USING(exercise_version_id) WHERE r.run_id=$1",
        )
        .bind(&tree.run_id)
        .fetch_one(connection)
        .await?;
        let answer_kind = answer_kind
            .as_deref()
            .ok_or(StorageError::Invalid("SNAPSHOT_EXERCISE_REQUIRED"))?;
        let matches = match (answer_kind, response) {
            ("TREE", SnapshotResponse::Tree {})
            | ("CLOSED_ANSWER", SnapshotResponse::ClosedAnswer { .. })
            | ("MOVE_SEQUENCE", SnapshotResponse::MoveSequence { .. }) => true,
            ("ONE_PLY", SnapshotResponse::Tree {}) => tree.nodes.len() <= 2,
            ("MOVE_AND_REPLY", SnapshotResponse::Tree {}) => {
                tree.nodes.len() <= 3 && tree.candidate_ids.len() <= 1
            }
            _ => false,
        };
        if !matches {
            return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
        }
    }
    Ok(())
}

#[derive(Debug)]
pub enum StorageError {
    Database(sqlx::Error),
    Invalid(&'static str),
    NotFound,
    Conflict,
    ConflictWith(&'static str),
    StaleSubmission,
    Capacity,
    EvaluatorUnavailable,
    RecoveryUnavailable,
    BlindCheckPending,
    BlindCheckUnavailable,
    AuditRequired,
    ImportActive,
    ItemVersionNotCurrent,
    RunAlreadyResolved,
    HelpUnavailable,
    ChallengeRepaired,
    PlayOutRouteRequired,
    EngineBudgetExhausted { retry_after_seconds: u64 },
    RateLimited,
    Forbidden,
    GuestDecisionPending,
    AlreadyClaimed,
    InvalidConfirmation,
    PaymentRequired,
    Gone(&'static str),
    Retryable(&'static str),
}
impl From<sqlx::Error> for StorageError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}
impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(_) => f.write_str("DATABASE_ERROR"),
            Self::Invalid(c) => f.write_str(c),
            Self::NotFound => f.write_str("NOT_FOUND"),
            Self::Conflict => f.write_str("IDEMPOTENCY_CONFLICT"),
            Self::ConflictWith(c) => f.write_str(c),
            Self::StaleSubmission => f.write_str("STALE_SUBMISSION"),
            Self::Capacity => f.write_str("ADMISSION_UNAVAILABLE"),
            Self::EvaluatorUnavailable => f.write_str("EVALUATOR_UNAVAILABLE"),
            Self::RecoveryUnavailable => f.write_str("RECOVERY_UNAVAILABLE"),
            Self::BlindCheckPending => f.write_str("BLIND_CHECK_PENDING"),
            Self::BlindCheckUnavailable => f.write_str("BLIND_CHECK_UNAVAILABLE"),
            Self::AuditRequired => f.write_str("AUDIT_REQUIRED"),
            Self::ImportActive => f.write_str("IMPORT_ALREADY_ACTIVE"),
            Self::ItemVersionNotCurrent => f.write_str("ITEM_VERSION_NOT_CURRENT"),
            Self::RunAlreadyResolved => f.write_str("RUN_ALREADY_RESOLVED"),
            Self::HelpUnavailable => f.write_str("HELP_UNAVAILABLE"),
            Self::ChallengeRepaired => f.write_str("CHALLENGE_REPAIRED"),
            Self::PlayOutRouteRequired => f.write_str("PLAY_OUT_ROUTE_REQUIRED"),
            Self::EngineBudgetExhausted { .. } => f.write_str("ENGINE_BUDGET_EXHAUSTED"),
            Self::RateLimited => f.write_str("RATE_LIMITED"),
            Self::Forbidden => f.write_str("FORBIDDEN"),
            Self::GuestDecisionPending => f.write_str("GUEST_DECISION_PENDING"),
            Self::AlreadyClaimed => f.write_str("GUEST_ALREADY_CLAIMED"),
            Self::InvalidConfirmation => f.write_str("INVALID_CONFIRMATION"),
            Self::PaymentRequired => f.write_str("PAYMENT_REQUIRED"),
            Self::Gone(code) => f.write_str(code),
            Self::Retryable(code) => f.write_str(code),
        }
    }
}
impl std::error::Error for StorageError {}
#[derive(Debug, PartialEq, Eq)]
pub struct AcceptedSubmission {
    pub submission_id: String,
    pub job_id: String,
    pub attempt_index: i32,
    pub duplicate: bool,
}
pub struct GuestCredentials {
    pub principal_id: String,
    pub secret: String,
}
impl std::fmt::Debug for GuestCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestCredentials")
            .field("principal_id", &self.principal_id)
            .field("secret", &"<redacted>")
            .finish()
    }
}
#[derive(Debug)]
pub struct SavedDraft {
    pub draft_id: String,
    pub revision: i64,
    pub forked: bool,
}
#[derive(Clone)]
pub struct Repository {
    pool: PgPool,
    validation: Arc<Semaphore>,
    max_pending_per_principal: i64,
    max_pending_global: i64,
    default_manifest: Option<Arc<str>>,
    recovery_limit: u32,
    import_max_games: NonZeroU32,
    blind_check_reservation_minutes: i32,
    challenge_evaluator: Option<Arc<dyn ChallengePositionEvaluator>>,
    playout_opponent: Option<Arc<dyn PlayOutOpponent>>,
    soundness_evaluator: Option<Arc<dyn PlayOutEvaluator>>,
    soundness_manifest: Option<Arc<str>>,
}

pub(crate) struct SubmissionSnapshot<'a> {
    pub run_id: &'a str,
    pub input: &'a str,
    pub blind_revision: bool,
}

pub(crate) struct SubmissionRequest<'a> {
    pub(crate) principal: &'a str,
    pub(crate) submission_id: &'a str,
    pub(crate) idempotency_key: &'a str,
    pub(crate) input: &'a str,
    pub(crate) policy: SubmissionPolicy<'a>,
}

#[derive(Clone, Copy)]
pub(crate) enum SubmissionPolicy<'a> {
    Legacy(&'a str),
    Server {
        run_id: &'a str,
        expected_previous: Option<&'a str>,
        blind_revision: bool,
    },
}
pub(crate) struct CanonicalSnapshot {
    pub(crate) snapshot: Value,
    pub(crate) bytes: Vec<u8>,
    pub(crate) digest: String,
}

pub(crate) struct Validated {
    pub(crate) canonical: CanonicalSnapshot,
    pub(crate) tree: TrainingSnapshot,
    pub(crate) legality: BTreeMap<String, NodeLegality>,
}

fn json_contains_nul(value: &Value) -> bool {
    match value {
        Value::String(s) => s.contains('\0'),
        Value::Array(items) => items.iter().any(json_contains_nul),
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| k.contains('\0') || json_contains_nul(v)),
        _ => false,
    }
}

pub(crate) fn canonicalize(input: &str) -> Result<CanonicalSnapshot, StorageError> {
    let (snapshot, bytes, digest) = snapshot_bytes(input).map_err(|code| {
        if code == "SNAPSHOT_INPUT_LIMIT" {
            StorageError::Invalid("INPUT_LIMIT")
        } else {
            StorageError::Invalid("INVALID_SNAPSHOT_JSON")
        }
    })?;
    if json_contains_nul(&snapshot) {
        return Err(StorageError::Invalid("INVALID_SNAPSHOT_JSON"));
    }
    Ok(CanonicalSnapshot {
        snapshot,
        bytes,
        digest,
    })
}

pub(crate) fn validate(
    canonical: CanonicalSnapshot,
    submitted: bool,
) -> Result<Validated, StorageError> {
    let tree: TrainingSnapshot = serde_json::from_value(canonical.snapshot.clone())
        .map_err(|_| StorageError::Invalid("INVALID_SNAPSHOT_SHAPE"))?;
    tree.validate().map_err(StorageError::Invalid)?;
    if submitted && tree.lifecycle != "SUBMITTED" {
        return Err(StorageError::Invalid("SUBMITTED_TREE_REQUIRED"));
    }
    let history = PositionHistory {
        start_fen: tree.history.start_fen.clone(),
        moves: tree.history.moves.clone(),
        completeness: tree.history.completeness.clone(),
    };
    let legality = derive_legality(&tree.root_fen, &history, &tree.nodes)
        .map_err(|_| StorageError::Invalid("INVALID_POSITION_HISTORY"))?;
    if tree.schema_version == "2.1.0" {
        verify_snapshot_legality(&tree.nodes, &legality)
            .map_err(|error| StorageError::Invalid(error.code()))?;
    }
    if tree.mode != "STRICT_OTB" && legality.values().any(|facts| !facts.strictly_legal) {
        return Err(StorageError::Invalid("ILLEGAL_ASSISTED_TREE"));
    }
    Ok(Validated {
        canonical,
        tree,
        legality,
    })
}

pub(crate) async fn lock_active_principal(
    connection: &mut PgConnection,
    principal: &str,
) -> Result<(), StorageError> {
    // FOR NO KEY UPDATE still serializes sibling commands and erasure/claim FOR UPDATE
    // while allowing worker FK checks (FOR KEY SHARE) on c2gm.principals without deadlocking.
    let active: Option<i32> = sqlx::query_scalar(
        "WITH locked AS MATERIALIZED (
           SELECT principal_id,erased_at,expires_at FROM c2gm.principals WHERE principal_id=$1 FOR NO KEY UPDATE
         )
         SELECT 1 FROM locked p WHERE erased_at IS NULL
         AND (expires_at IS NULL OR expires_at>clock_timestamp())
         AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
    ).bind(principal).fetch_optional(connection).await?;
    active.map(|_| ()).ok_or(StorageError::NotFound)
}

pub(crate) async fn reserve_coverage(
    connection: &mut PgConnection,
    job: &str,
    snapshot: &str,
    manifest: &str,
) -> Result<(), StorageError> {
    let (coverage_key, input) = coverage_reservation(snapshot, manifest)
        .map_err(|_| StorageError::Invalid("INVALID_COVERAGE_RESERVATION"))?;
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
         VALUES(gen_random_uuid()::text,$1,$2,'COVERAGE_PLAN',$3,true)",
    )
    .bind(job)
    .bind(coverage_key)
    .bind(input)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn replay_acceptance(
    connection: &mut PgConnection,
    request: &SubmissionRequest<'_>,
    canonical: &CanonicalSnapshot,
) -> Result<Option<AcceptedSubmission>, StorageError> {
    let row = sqlx::query(
        "SELECT prior.submission_id::text,prior.run_id::text,prior.snapshot_sha256::text,
                prior.manifest_sha256::text,prior.attempt_index,prior.job_id::text,prior.previous_submission_id::text
         FROM c2gm.principals p LEFT JOIN LATERAL (
           SELECT s.submission_id,s.run_id,s.snapshot_sha256,s.manifest_sha256,s.attempt_index,j.job_id,s.previous_submission_id
           FROM c2gm.submissions s JOIN c2gm.audit_jobs j ON j.submission_id=s.submission_id AND j.kind='INITIAL'
           WHERE s.principal_id=p.principal_id AND s.idempotency_key=$2
         ) prior ON true
         WHERE p.principal_id=$1 AND p.erased_at IS NULL
         AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp())
         AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
    ).bind(request.principal).bind(request.idempotency_key).fetch_optional(&mut *connection).await?.ok_or(StorageError::NotFound)?;
    let Some(submission_id) = row.try_get::<Option<String>, _>("submission_id")? else {
        return Ok(None);
    };
    let run_id: String = row.try_get("run_id")?;
    let same_intent = match request.policy {
        SubmissionPolicy::Legacy(manifest) => {
            row.try_get::<String, _>("manifest_sha256")? == manifest
        }
        SubmissionPolicy::Server {
            expected_previous,
            blind_revision,
            ..
        } => {
            if submission_id != request.submission_id
                || row
                    .try_get::<Option<String>, _>("previous_submission_id")?
                    .as_deref()
                    != expected_previous
            {
                return Err(StorageError::Conflict);
            }
            let was_blind_revision: bool = sqlx::query_scalar(
                "SELECT blind_revision_of IS NOT NULL FROM c2gm.submissions WHERE submission_id=$1",
            )
            .bind(&submission_id)
            .fetch_one(connection)
            .await?;
            was_blind_revision == blind_revision
        }
    };
    if row.try_get::<String, _>("snapshot_sha256")? != canonical.digest
        || canonical.snapshot.get("runId").and_then(Value::as_str) != Some(run_id.as_str())
        || !same_intent
    {
        return Err(StorageError::Conflict);
    }
    Ok(Some(AcceptedSubmission {
        submission_id,
        job_id: row.try_get("job_id")?,
        attempt_index: row.try_get("attempt_index")?,
        duplicate: true,
    }))
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!().run(pool).await
}
impl Repository {
    pub const DEFAULT_RECOVERY_LIMIT: u32 = 2;
    pub const DEFAULT_BLIND_CHECK_RESERVATION_MINUTES: i32 = 30;
    pub const MAX_BLIND_CHECK_RESERVATION_MINUTES: i32 = 1440;

    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn new(
        pool: PgPool,
        validation_parallelism: usize,
        max_pending_per_principal: i64,
        max_pending_global: i64,
    ) -> Result<Self, StorageError> {
        if validation_parallelism == 0 || max_pending_per_principal < 1 || max_pending_global < 1 {
            return Err(StorageError::Invalid("INVALID_ADMISSION_CONFIGURATION"));
        }
        Ok(Self {
            pool,
            validation: Arc::new(Semaphore::new(validation_parallelism)),
            max_pending_per_principal,
            max_pending_global,
            default_manifest: None,
            recovery_limit: Self::DEFAULT_RECOVERY_LIMIT,
            import_max_games: crate::import::DEFAULT_MAX_GAMES,
            blind_check_reservation_minutes: Self::DEFAULT_BLIND_CHECK_RESERVATION_MINUTES,
            challenge_evaluator: None,
            playout_opponent: None,
            soundness_evaluator: None,
            soundness_manifest: None,
        })
    }
    pub fn with_challenge_evaluator(
        mut self,
        evaluator: Arc<dyn ChallengePositionEvaluator>,
    ) -> Self {
        self.challenge_evaluator = Some(evaluator);
        self
    }
    pub fn with_playout_opponent(mut self, opponent: Arc<dyn PlayOutOpponent>) -> Self {
        self.playout_opponent = Some(opponent);
        self
    }
    pub(crate) fn playout_opponent(&self) -> Option<&Arc<dyn PlayOutOpponent>> {
        self.playout_opponent.as_ref()
    }
    pub fn with_soundness_evaluator(
        mut self,
        evaluator: Arc<dyn PlayOutEvaluator>,
        manifest_sha256: Option<String>,
    ) -> Self {
        self.soundness_evaluator = Some(evaluator);
        self.soundness_manifest = manifest_sha256.map(Arc::from);
        self
    }
    pub(crate) fn soundness_evaluator(&self) -> Option<&dyn PlayOutEvaluator> {
        self.soundness_evaluator.as_deref()
    }
    pub(crate) fn soundness_manifest(&self) -> Option<&str> {
        self.soundness_manifest.as_deref()
    }

    pub fn with_recovery_limit(mut self, limit: u32) -> Self {
        self.recovery_limit = limit;
        self
    }

    pub fn with_blind_check_reservation(mut self, minutes: i32) -> Result<Self, StorageError> {
        if !(1..=Self::MAX_BLIND_CHECK_RESERVATION_MINUTES).contains(&minutes) {
            return Err(StorageError::Invalid("INVALID_BLIND_CHECK_RESERVATION"));
        }
        self.blind_check_reservation_minutes = minutes;
        Ok(self)
    }

    async fn admit_pending_job(
        &self,
        connection: &mut PgConnection,
        principal: &str,
        required_slots: i64,
    ) -> Result<(), StorageError> {
        sqlx::query("SELECT pg_advisory_xact_lock(66892001)")
            .execute(&mut *connection)
            .await?;
        // An unanswered blind check, offered with attempt one, reserves a slot only for a
        // bounded window while its player can act; the revision itself bypasses the limits.
        let (total, pending): (i64, i64) = sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE committed.principal_id=$1) FROM (
               SELECT s.principal_id FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
               WHERE j.state IN ('QUEUED','RUNNING')
               UNION ALL SELECT r.principal_id FROM c2gm.runs r
               JOIN c2gm.submissions offered ON offered.run_id=r.run_id AND offered.attempt_index=1
               WHERE r.state='BLIND_CHECK'
                 AND offered.created_at>clock_timestamp()-make_interval(mins=>$2)
             ) committed
             JOIN c2gm.principals p ON p.principal_id=committed.principal_id
             WHERE p.erased_at IS NULL AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp())
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
        )
        .bind(principal)
        .bind(self.blind_check_reservation_minutes)
        .fetch_one(connection)
        .await?;
        if pending > self.max_pending_per_principal - required_slots
            || total > self.max_pending_global - required_slots
        {
            return Err(StorageError::Capacity);
        }
        Ok(())
    }

    /// Opaque 256-bit credentials; neither raw credential nor client owner claims are stored.
    pub async fn create_guest(&self, ttl_days: i32) -> Result<GuestCredentials, StorageError> {
        if !(1..=90).contains(&ttl_days) {
            return Err(StorageError::Invalid("INVALID_GUEST_TTL"));
        }
        let mut bytes = [0u8; 48];
        getrandom::fill(&mut bytes).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
        let hex = |input: &[u8]| input.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let principal_id = format!("guest-{}", hex(&bytes[..16]));
        let secret = format!("c2gm.guest.v1.{}", hex(&bytes[16..]));
        let hash = format!("{:x}", Sha256::digest(secret.as_bytes()));
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT INTO c2gm.principals(principal_id,kind,expires_at) VALUES($1,'GUEST',clock_timestamp()+make_interval(days=>$2))").bind(&principal_id).bind(ttl_days).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at) SELECT $1,principal_id,expires_at FROM c2gm.principals WHERE principal_id=$2").bind(hash).bind(&principal_id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(GuestCredentials {
            principal_id,
            secret,
        })
    }
    pub async fn authenticate_guest(&self, secret: &str) -> Result<Option<String>, StorageError> {
        if secret.len() != 78 || !secret.starts_with("c2gm.guest.v1.") {
            return Ok(None);
        }
        let hash = format!("{:x}", Sha256::digest(secret.as_bytes()));
        // Use `to_jsonb` for post-0032 columns so pre-0032 partial-migration upgrade fixtures keep working
        // while strictly excluding `PARKED` credentials once `0032` is present.
        Ok(sqlx::query_scalar(
            "SELECT c.principal_id::text
             FROM c2gm.credentials c
             JOIN c2gm.principals p USING(principal_id)
             WHERE credential_sha256=$1
               AND COALESCE(pg_catalog.to_jsonb(c)->>'scope','GUEST')='GUEST'
               AND c.revoked_at IS NULL
               AND c.expires_at>clock_timestamp()
               AND p.erased_at IS NULL
               AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp() OR (pg_catalog.to_jsonb(p)->>'retention_hold_at') IS NOT NULL)
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?)
    }
    pub fn default_manifest_sha256(&self) -> Option<&str> {
        self.default_manifest.as_deref()
    }

    /// CPU validation is bounded before entering Tokio's blocking pool.
    pub async fn accept_submission(
        &self,
        principal: &str,
        submission_id: &str,
        idempotency_key: &str,
        manifest: &str,
        input: &str,
    ) -> Result<AcceptedSubmission, StorageError> {
        self.accept(SubmissionRequest {
            principal,
            submission_id,
            idempotency_key,
            input,
            policy: SubmissionPolicy::Legacy(manifest),
        })
        .await
    }

    pub(crate) async fn accept_submission_expecting(
        &self,
        principal: &str,
        submission_id: &str,
        idempotency_key: &str,
        expected_previous: Option<&str>,
        snapshot: SubmissionSnapshot<'_>,
    ) -> Result<AcceptedSubmission, StorageError> {
        self.accept(SubmissionRequest {
            principal,
            submission_id,
            idempotency_key,
            input: snapshot.input,
            policy: SubmissionPolicy::Server {
                run_id: snapshot.run_id,
                expected_previous,
                blind_revision: snapshot.blind_revision,
            },
        })
        .await
    }

    async fn accept(
        &self,
        request: SubmissionRequest<'_>,
    ) -> Result<AcceptedSubmission, StorageError> {
        let SubmissionRequest {
            principal,
            submission_id,
            idempotency_key,
            input,
            policy,
        } = request;
        if input.len() > MAX_SNAPSHOT_BYTES
            || [principal, submission_id, idempotency_key]
                .iter()
                .any(|s| s.is_empty() || s.encode_utf16().count() > 128)
        {
            return Err(StorageError::Invalid("INPUT_LIMIT"));
        }
        let permit = self
            .validation
            .clone()
            .try_acquire_owned()
            .map_err(|_| StorageError::Capacity)?;
        let owned = input.to_string();
        let (permit, canonical) = tokio::task::spawn_blocking(move || {
            canonicalize(&owned).map(|canonical| (permit, canonical))
        })
        .await
        .map_err(|_| StorageError::Invalid("VALIDATION_FAILED"))??;
        if let SubmissionPolicy::Server { run_id, .. } = policy
            && canonical.snapshot.get("runId").and_then(Value::as_str) != Some(run_id)
        {
            return Err(StorageError::Invalid("RUN_CONTEXT_MISMATCH"));
        }
        {
            let mut connection = self.pool.acquire().await?;
            if let Some(accepted) = replay_acceptance(&mut connection, &request, &canonical).await?
            {
                return Ok(accepted);
            }
        }
        let (validated, facts) = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let validated = validate(canonical, true)?;
            let facts = serde_json::to_value(&validated.legality)
                .map_err(|_| StorageError::Invalid("INVALID_LEGALITY_FACTS"))?;
            Ok::<_, StorageError>((validated, facts))
        })
        .await
        .map_err(|_| StorageError::Invalid("VALIDATION_FAILED"))??;
        let mut tx = self.pool.begin().await?;
        if matches!(policy, SubmissionPolicy::Server { .. }) {
            crate::billing::entitlements::lock_principal_quota_scope(&mut tx, principal).await?;
            let _ = crate::billing::entitlements::resolve_effective_tier_for_principal(
                &mut tx, principal,
            )
            .await?;
        }
        lock_active_principal(&mut tx, principal).await?;
        if let Some(result) = replay_acceptance(&mut tx, &request, &validated.canonical).await? {
            tx.commit().await?;
            return Ok(result);
        }
        if matches!(policy, SubmissionPolicy::Server { .. }) {
            crate::billing::entitlements::enforce_submission_quota_in_tx(
                &mut tx,
                principal,
                &validated.tree.run_id,
                idempotency_key,
            )
            .await?;
        }
        let blind_revision = matches!(
            policy,
            SubmissionPolicy::Server {
                blind_revision: true,
                ..
            }
        );
        let run = sqlx::query(RUN_CONTEXT_QUERY)
            .bind(&validated.tree.run_id)
            .bind(principal)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StorageError::NotFound)?;
        let purpose: Option<String> = run.try_get("purpose")?;
        let is_benchmark = purpose.as_deref() == Some("BENCHMARK");
        let resolved: bool = run.try_get("resolved")?;
        if resolved && !blind_revision {
            return Err(if is_benchmark {
                StorageError::RunAlreadyResolved
            } else {
                StorageError::NotFound
            });
        }
        check_context(&mut tx, &run, &validated.tree).await?;
        let blind_pending = run.try_get::<String, _>("state")? == "BLIND_CHECK";
        if blind_pending && !blind_revision {
            return Err(StorageError::BlindCheckPending);
        }
        if blind_revision && !blind_pending {
            return Err(StorageError::BlindCheckUnavailable);
        }
        let last = sqlx::query(
            "SELECT s.submission_id::text,s.initial_submission_id::text,s.attempt_index,first.manifest_sha256::text
             FROM c2gm.submissions s JOIN c2gm.submissions first ON first.submission_id=s.initial_submission_id
             WHERE s.run_id=$1 ORDER BY s.attempt_index DESC LIMIT 1",
        ).bind(&validated.tree.run_id).fetch_optional(&mut *tx).await?;
        if is_benchmark && last.is_some() {
            return Err(StorageError::ConflictWith(
                "BENCHMARK_SINGLE_SUBMISSION_ONLY",
            ));
        }
        let previous = last
            .as_ref()
            .map(|row| row.try_get::<String, _>("submission_id"))
            .transpose()?;
        if let SubmissionPolicy::Server {
            expected_previous, ..
        } = policy
            && previous.as_deref() != expected_previous
        {
            return Err(StorageError::StaleSubmission);
        }
        let (index, first, frozen_manifest) = match last {
            Some(row) => (
                row.try_get::<i32, _>("attempt_index")? + 1,
                row.try_get::<String, _>("initial_submission_id")?,
                Some(row.try_get::<String, _>("manifest_sha256")?),
            ),
            None => (1, submission_id.into(), None),
        };
        let offer_blind_check = index == 1
            && matches!(policy, SubmissionPolicy::Server { .. })
            && review::blind_check_eligible(&mut tx, &validated.tree.run_id).await?;
        if !blind_revision {
            self.admit_pending_job(&mut tx, principal, if offer_blind_check { 2 } else { 1 })
                .await?;
        }
        if blind_revision {
            let original = review::pending_blind_check(&mut tx, &validated.tree.run_id).await?;
            if index != 2 || original.as_deref() != Some(first.as_str()) {
                return Err(StorageError::BlindCheckUnavailable);
            }
        }
        let manifest = match (policy, frozen_manifest) {
            (SubmissionPolicy::Legacy(requested), Some(frozen)) if requested != frozen => {
                return Err(StorageError::Invalid("FROZEN_EVALUATOR_MISMATCH"));
            }
            (SubmissionPolicy::Legacy(requested), _) => requested.to_owned(),
            (SubmissionPolicy::Server { .. }, Some(frozen)) => frozen,
            (SubmissionPolicy::Server { run_id, .. }, None) => {
                self.current_for(&mut tx, run_id).await?
            }
        };
        if index > 1024 {
            return Err(StorageError::Invalid("ATTEMPT_LIMIT"));
        }
        let insert = if blind_revision {
            sqlx::query(
                "INSERT INTO c2gm.submissions(submission_id,run_id,principal_id,mode,attempt_index,initial_submission_id,previous_submission_id,idempotency_key,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256,blind_revision_of) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$6)",
            )
        } else {
            sqlx::query(
                "INSERT INTO c2gm.submissions(submission_id,run_id,principal_id,mode,attempt_index,initial_submission_id,previous_submission_id,idempotency_key,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
            )
        };
        insert
            .bind(submission_id)
            .bind(&validated.tree.run_id)
            .bind(principal)
            .bind(&validated.tree.mode)
            .bind(index)
            .bind(&first)
            .bind(&previous)
            .bind(idempotency_key)
            .bind(&manifest)
            .bind(&validated.canonical.snapshot)
            .bind(&validated.canonical.bytes)
            .bind(&validated.canonical.digest)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                if error
                    .as_database_error()
                    .is_some_and(|db| db.is_unique_violation())
                {
                    StorageError::Conflict
                } else {
                    error.into()
                }
            })?;
        sqlx::query("INSERT INTO c2gm.submission_legality(submission_id,rules_version,facts) VALUES($1,$2,$3)")
            .bind(submission_id).bind(LEGALITY_RULES_VERSION).bind(&facts).execute(&mut *tx).await?;
        let job_id = sqlx::query_scalar::<_, String>("SELECT gen_random_uuid()::text")
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256) VALUES($1,$2,$3,$4)").bind(&job_id).bind(submission_id).bind(&manifest).bind(&validated.canonical.digest).execute(&mut *tx).await?;
        reserve_coverage(&mut tx, &job_id, &validated.canonical.digest, &manifest).await?;
        exposures::record_entered_lines(&mut tx, principal, &validated.tree, &validated.legality)
            .await?;
        if offer_blind_check || blind_revision {
            let kind = if offer_blind_check {
                review::ReviewEventKind::BlindCheckOffered
            } else {
                review::ReviewEventKind::BlindCheckConfirmed
            };
            review::insert_review_event(&mut tx, &validated.tree.run_id, Some(submission_id), kind)
                .await?;
        }
        sqlx::query("UPDATE c2gm.runs SET state=$2,revision=revision+1 WHERE run_id=$1")
            .bind(&validated.tree.run_id)
            .bind(if offer_blind_check {
                "BLIND_CHECK"
            } else {
                "AUDITING"
            })
            .execute(&mut *tx)
            .await?;
        if blind_revision {
            classify(&mut tx, &validated.tree.run_id).await?;
        } else if index == 1 {
            crate::progression::on_first_attempt(&mut tx, &validated.tree.run_id).await?;
        }
        tx.commit().await?;
        Ok(AcceptedSubmission {
            submission_id: submission_id.into(),
            job_id,
            attempt_index: index,
            duplicate: false,
        })
    }

    pub async fn progress(
        &self,
        principal: &str,
        job: &str,
    ) -> Result<Option<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT CASE WHEN r.state='BLIND_CHECK' THEN 'QUEUED' ELSE j.state END FROM c2gm.job_progress j
             JOIN c2gm.runs r USING(run_id)
             JOIN c2gm.principals p ON p.principal_id=$1
             WHERE j.job_id=$2 AND j.principal_id IN (SELECT c2gm.principal_scope($1))
               AND p.erased_at IS NULL AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp())
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
        )
        .bind(principal)
        .bind(job)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn game_job_progress(
        &self,
        principal: &str,
        job: &str,
    ) -> Result<Option<(String, i32, i32)>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT j.state, j.plies_done, (jsonb_array_length(sg.moves) + 1)::integer AS total_plies
             FROM c2gm.game_analysis_jobs j
             JOIN c2gm.source_games sg USING(source_game_id)
             JOIN c2gm.principals p ON p.principal_id=$1
             WHERE j.job_id=$2 AND j.principal_id IN (SELECT c2gm.principal_scope($1))
               AND p.erased_at IS NULL AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp())
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)",
        )
        .bind(principal)
        .bind(job)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn receipt_evidence(
        &self,
        principal: &str,
        run: &str,
    ) -> Result<Option<Value>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'resolution', to_jsonb(res),
               'initialAudit', to_jsonb(initial),
               'finalAudit', COALESCE(to_jsonb(final), to_jsonb(repaired)),
               'challenges', COALESCE(ch.items, '[]'::jsonb)
             )
             FROM c2gm.resolutions res
             JOIN c2gm.runs r USING(run_id)
             JOIN c2gm.principals viewer ON viewer.principal_id=$2
             JOIN c2gm.principals owner ON owner.principal_id=r.principal_id
             LEFT JOIN c2gm.training_blocks b USING(block_id)
             LEFT JOIN c2gm.audits initial ON initial.audit_id=res.initial_audit_id
             LEFT JOIN c2gm.audits final ON final.audit_id=res.final_audit_id
             LEFT JOIN LATERAL (
               SELECT a.*
               FROM c2gm.challenges c
               JOIN c2gm.audits a ON a.audit_id=c.source_audit_id
               WHERE res.verification_kind='CHALLENGES'
                 AND c.run_id=res.run_id
                 AND c.challenge_id IN (SELECT jsonb_array_elements_text(res.challenge_ids))
               ORDER BY a.sequence DESC, c.challenge_id
               LIMIT 1
             ) repaired ON true
             LEFT JOIN LATERAL (
               SELECT COALESCE(jsonb_agg(
                 jsonb_build_object(
                   'challenge', to_jsonb(c),
                   'attempts', COALESCE((
                     SELECT jsonb_agg(to_jsonb(ca) ORDER BY ca.entered_at, ca.attempt_id)
                     FROM c2gm.challenge_attempts ca
                     WHERE ca.challenge_id=c.challenge_id AND ca.entered_at<=res.resolved_at
                   ), '[]'::jsonb),
                   'verifications', COALESCE((
                     SELECT jsonb_agg(to_jsonb(cv) ORDER BY cv.completed_at, cv.verification_id)
                     FROM c2gm.challenge_verifications cv
                     WHERE cv.challenge_id=c.challenge_id AND cv.completed_at<=res.resolved_at
                   ), '[]'::jsonb)
                 )
                 ORDER BY c.challenge_id
               ), '[]'::jsonb) AS items
               FROM c2gm.challenges c
               WHERE res.verification_kind='CHALLENGES'
                 AND c.run_id=res.run_id
                 AND c.challenge_id IN (SELECT jsonb_array_elements_text(res.challenge_ids))
             ) ch ON true
             WHERE r.run_id=$1
               AND r.principal_id IN (SELECT c2gm.principal_scope($2))
               AND viewer.erased_at IS NULL
               AND (viewer.expires_at IS NULL OR viewer.expires_at>clock_timestamp())
               AND owner.erased_at IS NULL
               AND (r.block_id IS NULL OR b.closed_at IS NOT NULL)",
        )
        .bind(run)
        .bind(principal)
        .fetch_optional(&self.pool)
        .await?)
    }
    pub async fn save_draft(
        &self,
        principal: &str,
        draft_id: &str,
        base_revision: i64,
        input: &str,
    ) -> Result<SavedDraft, StorageError> {
        if input.len() > 2_097_152
            || !(0..SAFE_REVISION).contains(&base_revision)
            || draft_id.is_empty()
            || draft_id.encode_utf16().count() > 128
        {
            return Err(StorageError::Invalid("INVALID_DRAFT"));
        }
        let validated = self.validate_draft(input).await?;
        let mut tx = self.pool.begin().await?;
        lock_active_principal(&mut tx, principal).await?;
        let run = sqlx::query(RUN_CONTEXT_QUERY)
            .bind(&validated.tree.run_id)
            .bind(principal)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StorageError::NotFound)?;
        check_context(&mut tx, &run, &validated.tree).await?;
        let result = write_draft(
            &mut tx,
            DraftTarget::Legacy(draft_id),
            base_revision,
            &validated,
        )
        .await?;
        tx.commit().await?;
        Ok(result)
    }

    async fn validate_draft(&self, input: &str) -> Result<Validated, StorageError> {
        let permit = self
            .validation
            .clone()
            .try_acquire_owned()
            .map_err(|_| StorageError::Capacity)?;
        let owned = input.to_string();
        let validated = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            validate(canonicalize(&owned)?, false)
        })
        .await
        .map_err(|_| StorageError::Invalid("VALIDATION_FAILED"))??;
        if validated.tree.lifecycle != "DRAFT" {
            return Err(StorageError::Invalid("DRAFT_REQUIRED"));
        }
        Ok(validated)
    }
}

#[derive(Clone, Copy)]
enum DraftTarget<'a> {
    New,
    Existing(&'a str),
    Legacy(&'a str),
}

async fn write_draft(
    connection: &mut PgConnection,
    target: DraftTarget<'_>,
    base_revision: i64,
    validated: &Validated,
) -> Result<SavedDraft, StorageError> {
    let run_id = &validated.tree.run_id;
    let draft_id = match target {
        DraftTarget::New => None,
        DraftTarget::Existing(id) | DraftTarget::Legacy(id) => Some(id),
    };
    if let Some(id) = draft_id {
        let existing: Option<(String, i64)> = sqlx::query_as(
            "SELECT run_id::text,revision FROM c2gm.drafts WHERE draft_id=$1 AND (run_id=$2 OR $3) FOR UPDATE",
        )
        .bind(id)
        .bind(run_id)
        .bind(matches!(target, DraftTarget::Legacy(_)))
        .fetch_optional(&mut *connection)
        .await?;
        if let Some((owner_run, revision)) = existing {
            if owner_run != *run_id {
                return Err(StorageError::NotFound);
            }
            if revision == base_revision {
                let revision = base_revision
                    .checked_add(1)
                    .ok_or(StorageError::Invalid("REVISION_LIMIT"))?;
                sqlx::query("UPDATE c2gm.drafts SET revision=$1,snapshot=$2,updated_at=clock_timestamp() WHERE draft_id=$3")
                    .bind(revision).bind(&validated.canonical.snapshot).bind(id).execute(connection).await?;
                return Ok(SavedDraft {
                    draft_id: id.into(),
                    revision,
                    forked: false,
                });
            }
            return insert_draft(connection, None, Some(id), validated).await;
        }
        if matches!(target, DraftTarget::Existing(_)) {
            return Err(StorageError::NotFound);
        }
    }
    if base_revision != 0 {
        return Err(StorageError::Conflict);
    }
    insert_draft(connection, draft_id, None, validated).await
}

async fn insert_draft(
    connection: &mut PgConnection,
    id: Option<&str>,
    conflict_of: Option<&str>,
    validated: &Validated,
) -> Result<SavedDraft, StorageError> {
    let draft_id: String = sqlx::query_scalar(
        "INSERT INTO c2gm.drafts(draft_id,run_id,revision,snapshot,conflict_of)
         VALUES(COALESCE($1,gen_random_uuid()::text),$2,1,$3,$4) RETURNING draft_id::text",
    )
    .bind(id)
    .bind(&validated.tree.run_id)
    .bind(&validated.canonical.snapshot)
    .bind(conflict_of)
    .fetch_one(connection)
    .await?;
    Ok(SavedDraft {
        draft_id,
        revision: 1,
        forked: conflict_of.is_some(),
    })
}

pub(crate) fn truncate_error_msg(msg: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(msg.len());
    while !msg.is_char_boundary(end) {
        end -= 1;
    }
    &msg[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_error_msg_respects_utf8_char_boundaries() {
        let s = "err: aé🦀 tail";
        assert_eq!(truncate_error_msg(s, 7), "err: a");
        assert_eq!(truncate_error_msg(s, 8), "err: aé");
        assert_eq!(truncate_error_msg(s, 10), "err: aé");
        assert_eq!(truncate_error_msg(s, 12), "err: aé🦀");
        assert_eq!(truncate_error_msg(s, 0), "");
        assert_eq!(truncate_error_msg(s, 512), s);
    }

    #[test]
    fn storage_replays_version_21_legality_and_accepts_the_original_capture() {
        let fixtures: Vec<Value> = serde_json::from_str(include_str!(
            "../../../packages/contracts/fixtures/snapshots-v2.json"
        ))
        .unwrap();
        let input = |id: &str| {
            fixtures.iter().find(|fixture| fixture["id"] == id).unwrap()["input"]
                .as_str()
                .unwrap()
        };
        assert!(validate(canonicalize(input("submitted")).unwrap(), true).is_ok());
        let v21 = input("v21-optional-reasons-absent");
        assert!(validate(canonicalize(v21).unwrap(), true).is_ok());
        assert!(matches!(
            validate(canonicalize(input("v21-wrong-declared-fen")).unwrap(), true),
            Err(StorageError::Invalid("LEGALITY_EVIDENCE_MISMATCH"))
        ));
    }
}
