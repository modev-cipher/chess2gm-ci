use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use chess2gm_contracts::{
    evidence::PolicyCoverage,
    worker::{WorkerBudget, work_input_sha256},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use tokio::{sync::watch, task::JoinSet, time};

use crate::{
    engine::human::{
        HumanPolicy, HumanPolicyDistribution, HumanPolicyUnavailable, UnavailableHumanPolicy,
    },
    observe::ObserveHandle,
    storage::{LEGALITY_RULES_VERSION, Repository},
};

use super::{
    evaluator::{
        AssessmentContext, Assessor, AuthoredExercise, EvaluationContext, EvaluationFailure,
        Evaluator, FinalAssessment, RecordedWork, RubricAssessment, UnitResult, WorkAssignment,
    },
    planner::{ExerciseAssessment, Plan, PlanError, PlanSource, WorkKind, plan, plan_digest},
    retryable,
    stage::{
        apply_job_ending, cancel_inactive_jobs, end_exhausted_jobs_with_limit,
        reconcile_ended_jobs_with_limit,
    },
};

const RECONCILE_BATCH: i64 = 64;

#[derive(Clone, Copy)]
pub struct WorkerTiming {
    lease_seconds: i32,
    poll_interval: Duration,
    reconcile_interval: Duration,
    recovery_limit: u32,
}

impl Default for WorkerTiming {
    fn default() -> Self {
        Self {
            lease_seconds: 30,
            poll_interval: Duration::from_millis(250),
            reconcile_interval: Duration::from_secs(10),
            recovery_limit: Repository::DEFAULT_RECOVERY_LIMIT,
        }
    }
}

impl WorkerTiming {
    pub fn new(lease_seconds: i32, poll_interval: Duration) -> Option<Self> {
        ((1..=300).contains(&lease_seconds) && !poll_interval.is_zero()).then_some(Self {
            lease_seconds,
            poll_interval,
            ..Self::default()
        })
    }

    pub fn with_reconcile_seconds(mut self, seconds: std::num::NonZeroU32) -> Self {
        self.reconcile_interval = Duration::from_secs(seconds.get().into());
        self
    }

    pub fn with_recovery_limit(mut self, limit: u32) -> Self {
        self.recovery_limit = limit;
        self
    }
}

pub async fn supervise<E: Evaluator + 'static, A: Assessor + 'static>(
    pool: PgPool,
    worker_count: usize,
    timing: WorkerTiming,
    evaluator: E,
    assessor: A,
    shutdown: watch::Receiver<bool>,
) {
    supervise_with_observe(
        pool,
        worker_count,
        timing,
        evaluator,
        assessor,
        shutdown,
        None,
    )
    .await;
}

pub async fn supervise_with_observe<E: Evaluator + 'static, A: Assessor + 'static>(
    pool: PgPool,
    worker_count: usize,
    timing: WorkerTiming,
    evaluator: E,
    assessor: A,
    shutdown: watch::Receiver<bool>,
    observe: Option<Arc<ObserveHandle>>,
) {
    let evaluator = Arc::new(evaluator);
    let assessor = Arc::new(assessor);
    let mut workers = JoinSet::new();
    workers.spawn(maintain(pool.clone(), timing, shutdown.clone()));
    for _ in 0..worker_count {
        let worker = Worker {
            pool: pool.clone(),
            timing,
            evaluator: evaluator.clone(),
            assessor: assessor.clone(),
            observe: observe.clone(),
        };
        let signal = shutdown.clone();
        workers.spawn(worker.run(signal));
    }
    while let Some(result) = workers.join_next().await {
        if result.is_err() {
            eprintln!("Audit worker exited unexpectedly");
        }
    }
}

async fn maintain(pool: PgPool, timing: WorkerTiming, mut shutdown: watch::Receiver<bool>) {
    let mut timer = time::interval(timing.reconcile_interval);
    timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    loop {
        let pass = async {
            timer.tick().await;
            if let Err(error) = cancel_inactive_jobs(&pool, RECONCILE_BATCH as i32).await {
                log_database_error(&error);
            }
            if let Err(error) =
                end_exhausted_jobs_with_limit(&pool, RECONCILE_BATCH, timing.recovery_limit).await
            {
                log_database_error(&error);
            }
            if let Err(error) =
                reconcile_ended_jobs_with_limit(&pool, RECONCILE_BATCH, timing.recovery_limit).await
            {
                log_database_error(&error);
            }
            if let Err(error) =
                crate::storage::benchmarks::abandon_expired_benchmarks(&pool, None, RECONCILE_BATCH)
                    .await
            {
                eprintln!("Benchmark abandonment sweep failed: {error}");
            }
        };
        tokio::select! {
            biased;
            _ = stopped(&mut shutdown) => return,
            _ = pass => {}
        }
    }
}

struct Worker<E, A> {
    pool: PgPool,
    timing: WorkerTiming,
    evaluator: Arc<E>,
    assessor: Arc<A>,
    observe: Option<Arc<ObserveHandle>>,
}

#[derive(sqlx::FromRow)]
struct Claim {
    job_id: String,
    submission_id: String,
    run_id: String,
    kind: String,
    input_sha256: String,
    manifest_sha256: String,
    lease_token: i64,
    max_work_units: i32,
    seal_eligible: bool,
    plan_sha256: Option<String>,
}

#[derive(sqlx::FromRow)]
struct WorkRow {
    id: String,
    coverage_key: String,
    kind: String,
    input: Value,
    required: bool,
    result: Option<Value>,
}

#[derive(sqlx::FromRow)]
struct JobInput {
    snapshot: Value,
    facts: Option<Value>,
    rules_version: Option<String>,
    budget: Option<Value>,
    rubric: Option<Value>,
    verification_sha256: Option<String>,
}

struct Publication {
    status: &'static str,
    faults: Value,
    grade: Value,
    evidence: Value,
    rubric_work: Option<(String, Value)>,
}

impl Publication {
    fn limited(status: &'static str, reason: &'static str) -> Self {
        Self {
            status,
            faults: json!([]),
            grade: Value::Null,
            evidence: json!({"limitations":[reason],"notAssessed":[reason],"familyResults":{}}),
            rubric_work: None,
        }
    }

    fn assessed(result: FinalAssessment) -> Result<Self, EvaluationFailure> {
        match result {
            FinalAssessment::Complete {
                faults,
                grade,
                evidence,
            } if evidence.is_object()
                && grade.as_ref().is_none_or(|grade| grade.validate().is_ok()) =>
            {
                Ok(Self {
                    status: "COMPLETE",
                    faults: json!(faults),
                    grade: json!(grade),
                    evidence,
                    rubric_work: None,
                })
            }
            FinalAssessment::Partial { evidence } if evidence.is_object() => Ok(Self {
                status: "PARTIAL",
                faults: json!([]),
                grade: Value::Null,
                evidence,
                rubric_work: None,
            }),
            _ => Err(EvaluationFailure),
        }
    }

    fn rubric(
        assessment: RubricAssessment,
        row: &WorkRow,
        assignment: &WorkAssignment,
        plan_covered: bool,
    ) -> Result<Self, EvaluationFailure> {
        let mut publication = Self::assessed(assessment.outcome)?;
        if publication.status == "COMPLETE" && !plan_covered {
            return Err(EvaluationFailure);
        }
        let value = assignment.correlate(json!({
            "workKind":"RUBRIC","status":publication.status,"error":null,
            "assessment":{
                "coverage":assessment.coverage,
                "rules":assessment.rules,
                "grade":publication.grade,
                "humanPolicy":null,
                "limitations":assessment.limitations,
            },
        }));
        let result = serde_json::from_value(value).map_err(|_| EvaluationFailure)?;
        let payload = assignment.checked_payload(UnitResult::Assessment(result))?;
        if let Some(retained) = row.result.as_ref().filter(|value| covered(value)) {
            if retained["assessment"] != payload["assessment"]
                || retained["status"] != payload["status"]
            {
                return Ok(Self::limited("PARTIAL", "RETAINED_RUBRIC_MISMATCH"));
            }
        } else {
            publication.rubric_work = Some((row.id.clone(), payload));
        }
        Ok(publication)
    }
}

impl<E: Evaluator, A: Assessor + 'static> Worker<E, A> {
    async fn run(self, mut shutdown: watch::Receiver<bool>) {
        let mut entropy = [0; 16];
        if getrandom::fill(&mut entropy).is_err() {
            eprintln!("Audit worker could not initialize its identity");
            return;
        }
        let worker = format!("audit-{:032x}", u128::from_ne_bytes(entropy));
        loop {
            let claim = sqlx::query_as::<_, Claim>(
                "SELECT c.job_id::text,s.submission_id::text,s.run_id::text,c.kind,c.input_sha256::text,c.manifest_sha256::text,
                   lease_token,max_work_units,sealed_plan_eligible IS TRUE AS seal_eligible,plan_sha256::text
                 FROM c2gm.claim_job($1,$2) c JOIN c2gm.submissions s USING(submission_id)",
            )
            .bind(&worker)
            .bind(self.timing.lease_seconds)
            .fetch_optional(&self.pool);
            let claim = tokio::select! {
                biased;
                _ = stopped(&mut shutdown) => return,
                claim = claim => claim,
            };
            match claim {
                Ok(Some(claim)) => {
                    self.run_claim(&claim, &worker, &mut shutdown).await;
                    continue;
                }
                Ok(None) => {}
                Err(error) => log_database_error(&error),
            }
            tokio::select! {
                _ = stopped(&mut shutdown) => return,
                _ = time::sleep(self.timing.poll_interval) => {}
            }
        }
    }

    async fn run_claim(&self, claim: &Claim, worker: &str, shutdown: &mut watch::Receiver<bool>) {
        let started = Instant::now();
        if let Some(observe) = &self.observe {
            observe.log_job_event(&claim.job_id, "audit", "CLAIMED", None, None);
        }
        let (request_stop, stop) = watch::channel(false);
        let work = self.process(claim, worker, stop, started);
        tokio::pin!(work);
        let lease = Duration::from_secs(self.timing.lease_seconds as u64);
        let interval = lease / 3;
        let renew = async {
            let mut renewed = time::Instant::now();
            let mut timer = time::interval_at(renewed + interval, interval);
            timer.set_missed_tick_behavior(time::MissedTickBehavior::Delay);
            loop {
                timer.tick().await;
                let attempt = time::Instant::now();
                match time::timeout_at(renewed + lease, self.heartbeat(claim, worker)).await {
                    Ok(Ok(true)) => renewed = attempt,
                    Ok(Ok(false)) | Err(_) => return,
                    Ok(Err(error)) => {
                        log_database_error(&error);
                        if renewed.elapsed() >= lease {
                            return;
                        }
                        timer.reset_after(interval / 2);
                    }
                }
            }
        };
        tokio::select! {
            biased;
            _ = stopped(shutdown) => {}
            _ = renew => {}
            result = &mut work => {
                if let Err(error) = result {
                    log_database_error(&error);
                    if let Some(observe) = &self.observe {
                        let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                        observe.log_job_event(
                            &claim.job_id,
                            "audit",
                            "FAILED",
                            Some(elapsed),
                            Some("DATABASE_ERROR"),
                        );
                        observe.record_job_outcome("audit", "FAILED");
                    }
                }
                return;
            }
        }
        request_stop.send_replace(true);
        let _ = time::timeout(Duration::from_secs(1), &mut work).await;
    }

    async fn heartbeat(&self, claim: &Claim, worker: &str) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar("SELECT c2gm.heartbeat_job($1,$2,$3,$4)")
            .bind(&claim.job_id)
            .bind(worker)
            .bind(claim.lease_token)
            .bind(self.timing.lease_seconds)
            .fetch_one(&self.pool)
            .await
    }

    async fn defer_for_budget(&self, claim: &Claim, worker: &str) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar("SELECT c2gm.defer_job_for_budget($1,$2,$3,$4)")
            .bind(&claim.job_id)
            .bind(worker)
            .bind(claim.lease_token)
            .bind(2_i32)
            .fetch_one(&self.pool)
            .await
    }

    async fn process(
        &self,
        claim: &Claim,
        worker: &str,
        stop: watch::Receiver<bool>,
        started: Instant,
    ) -> Result<(), sqlx::Error> {
        if !claim.seal_eligible {
            let publication = Publication::limited("PARTIAL", "LEGACY_PLAN");
            return self
                .finish(claim, worker, &publication, &stop, started)
                .await;
        }
        let input = sqlx::query_as::<_, JobInput>(
            "SELECT s.snapshot,l.facts,l.rules_version,m.descriptor->'budget' AS budget,
               e.rubric,e.verification_sha256::text
             FROM c2gm.submissions s JOIN c2gm.runs r USING(run_id)
             JOIN c2gm.evaluator_manifests m ON m.manifest_sha256=$2
             LEFT JOIN c2gm.submission_legality l USING(submission_id)
             LEFT JOIN c2gm.exercise_versions e ON e.exercise_version_id=r.exercise_version_id AND e.status='VALIDATED'
             WHERE s.submission_id=$1",
        )
        .bind(&claim.submission_id)
        .bind(&claim.manifest_sha256)
        .fetch_one(&self.pool)
        .await?;
        let exercise =
            input
                .rubric
                .zip(input.verification_sha256)
                .map(|(rubric, verification_sha256)| {
                    Arc::new(AuthoredExercise {
                        rubric,
                        verification_sha256,
                    })
                });

        let sealed_digest = if let Some(digest) = &claim.plan_sha256 {
            digest.clone()
        } else {
            let context = PlanInput {
                snapshot: input.snapshot.clone(),
                facts: input.facts,
                rules_version: input.rules_version,
                budget: input.budget,
                input_sha256: claim.input_sha256.clone(),
                manifest_sha256: claim.manifest_sha256.clone(),
                max_work_units: claim.max_work_units as usize,
                exercise: exercise.clone(),
            };
            let assessor = self.assessor.clone();
            let prepared =
                tokio::task::spawn_blocking(move || context.plan(assessor.as_ref())).await;
            if *stop.borrow() {
                return Ok(());
            }
            match prepared {
                Ok(Ok(plan)) => {
                    if !self.seal(claim, worker, &plan, &stop, started).await? {
                        return Ok(());
                    }
                    plan.plan_sha256
                }
                failure => {
                    let (status, reason) = if matches!(failure, Ok(Err(PlanError::PlanBudget))) {
                        ("PARTIAL", "PLAN_BUDGET")
                    } else {
                        ("FAILED", "PLAN_UNAVAILABLE")
                    };
                    return self
                        .finish(
                            claim,
                            worker,
                            &Publication::limited(status, reason),
                            &stop,
                            started,
                        )
                        .await;
                }
            }
        };

        let units = sqlx::query_as::<_, WorkRow>(
            "SELECT work_unit_id::text AS id,coverage_key::text,kind,input,required,result
             FROM c2gm.work_units WHERE job_id=$1 AND required
             ORDER BY CASE kind WHEN 'COVERAGE_PLAN' THEN 0 WHEN 'RUBRIC' THEN 3 WHEN 'HUMAN_POLICY' THEN 2 ELSE 1 END,
                 coverage_key",
        )
        .bind(&claim.job_id)
        .fetch_all(&self.pool)
        .await?;
        let workload_digest = plan_digest(units.iter().map(|row| {
            (
                row.coverage_key.as_str(),
                row.input["workInputSha256"].as_str().unwrap_or_default(),
            )
        }));
        if workload_digest != sealed_digest {
            return self
                .finish(
                    claim,
                    worker,
                    &Publication::limited("FAILED", "INVALID_PLAN"),
                    &stop,
                    started,
                )
                .await;
        }
        let mut prior = Vec::with_capacity(units.len());
        let mut required_missing = false;
        let mut publication = None;
        let mut human_error = None;
        let mut human_policy = None;
        for row in units {
            if *stop.borrow() {
                return Ok(());
            }
            let Ok(assignment) = row.assignment(claim) else {
                return self
                    .finish(
                        claim,
                        worker,
                        &Publication::limited("FAILED", "INVALID_PLAN"),
                        &stop,
                        started,
                    )
                    .await;
            };
            if assignment.kind == WorkKind::Rubric {
                if let Some(exercise) = exercise.clone() {
                    let context = AssessmentContext {
                        exercise,
                        snapshot: input.snapshot,
                        prior,
                        descriptor: assignment.descriptor.clone(),
                        covered: !required_missing,
                    };
                    publication = self
                        .assessor
                        .assess(context, stop.clone())
                        .await
                        .and_then(|assessment| {
                            Publication::rubric(assessment, &row, &assignment, !required_missing)
                        })
                        .ok();
                }
                break;
            }
            let payload = if let Some(value) = row.result.filter(covered) {
                value
            } else if assignment.kind == WorkKind::CoveragePlan {
                return self
                    .finish(
                        claim,
                        worker,
                        &Publication::limited("FAILED", "INVALID_PLAN"),
                        &stop,
                        started,
                    )
                    .await;
            } else {
                let payload = if assignment.kind == WorkKind::HumanPolicy {
                    evaluate_human(&assignment, stop.clone()).await
                } else {
                    match self
                        .evaluator
                        .evaluate(
                            &assignment,
                            EvaluationContext {
                                snapshot: &input.snapshot,
                                exercise: exercise.as_deref(),
                                prior: &prior,
                            },
                            stop.clone(),
                        )
                        .await
                    {
                        Ok(UnitResult::WaitingForBudget) => {
                            if *stop.borrow() {
                                return Ok(());
                            }
                            let _ = self.defer_for_budget(claim, worker).await?;
                            if let Some(observe) = &self.observe {
                                let elapsed = u64::try_from(started.elapsed().as_millis())
                                    .unwrap_or(u64::MAX);
                                observe.log_job_event(
                                    &claim.job_id,
                                    "audit",
                                    "WAITING_FOR_BUDGET",
                                    Some(elapsed),
                                    Some("WAITING_FOR_BUDGET"),
                                );
                                observe.record_job_outcome("audit", "WAITING_FOR_BUDGET");
                            }
                            return Ok(());
                        }
                        other => other
                            .and_then(|result| assignment.checked_payload(result))
                            .unwrap_or_else(|_| assignment.failure("EVALUATION_FAILED")),
                    }
                };
                if *stop.borrow() {
                    return Ok(());
                }
                let mut connection = self.pool.acquire().await?;
                if *stop.borrow()
                    || !record(
                        &mut connection,
                        &row.id,
                        worker,
                        claim.lease_token,
                        &payload,
                    )
                    .await?
                {
                    return Ok(());
                }
                payload
            };
            required_missing |= !covered(&payload);
            if assignment.kind == WorkKind::HumanPolicy {
                human_error = payload["error"].as_str().map(str::to_owned);
                human_policy = payload["assessment"]["humanPolicy"]
                    .as_object()
                    .map(|value| Value::Object(value.clone()));
            }
            prior.push(RecordedWork {
                coverage_key: row.coverage_key,
                kind: assignment.kind,
                descriptor: assignment.descriptor,
                payload,
            });
        }

        let unavailable = HumanPolicyUnavailable::CapabilityUnavailable.code();
        let human_error = human_error.as_deref();
        let mut publication = publication.unwrap_or_else(|| {
            let reason = if human_error == Some(unavailable) {
                unavailable
            } else if required_missing {
                "REQUIRED_WORK_INCOMPLETE"
            } else {
                "ASSESSMENT_UNAVAILABLE"
            };
            Publication::limited("PARTIAL", reason)
        });
        if human_policy.is_none() {
            publication.evidence["humanPolicyUnavailableReason"] =
                json!(human_error.unwrap_or(unavailable));
        }
        publication.evidence["humanPolicy"] = human_policy.unwrap_or(Value::Null);
        self.finish(claim, worker, &publication, &stop, started)
            .await
    }

    async fn seal(
        &self,
        claim: &Claim,
        worker: &str,
        plan: &Plan,
        stop: &watch::Receiver<bool>,
        started: Instant,
    ) -> Result<bool, sqlx::Error> {
        let Some(reservation) = plan
            .units
            .iter()
            .find(|unit| unit.kind() == WorkKind::CoveragePlan)
        else {
            return Ok(false);
        };
        let workload: Vec<_> = plan.units.iter()
            .filter(|unit| unit.kind() != WorkKind::CoveragePlan)
            .map(|unit| json!({"coverage_key":unit.coverage_key,"kind":unit.kind().as_str(),"input":plan.unit_input(unit)}))
            .collect();
        let mut tx = self.pool.begin().await?;
        let valid: Option<bool> = sqlx::query_scalar(
            "SELECT state='RUNNING' AND lease_owner=$2 AND lease_token=$3 AND lease_until>clock_timestamp()
                    AND plan_sealed_at IS NULL FROM c2gm.audit_jobs WHERE job_id=$1 FOR UPDATE",
        ).bind(&claim.job_id).bind(worker).bind(claim.lease_token).fetch_optional(&mut *tx).await?;
        if valid != Some(true) || *stop.borrow() {
            return Ok(false);
        }
        let reserved = sqlx::query_as::<_, WorkRow>(
            "SELECT work_unit_id::text AS id,coverage_key::text,kind,input,required,result
             FROM c2gm.work_units WHERE job_id=$1 AND coverage_key=$2
             AND NOT EXISTS(SELECT FROM c2gm.work_units WHERE job_id=$1 AND coverage_key<>$2)",
        )
        .bind(&claim.job_id)
        .bind(&reservation.coverage_key)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(reserved) = reserved.filter(|row| {
            row.required
                && row.result.is_none()
                && row.kind == WorkKind::CoveragePlan.as_str()
                && row.input == plan.unit_input(reservation)
        }) else {
            tx.rollback().await?;
            self.finish(
                claim,
                worker,
                &Publication::limited("FAILED", "INVALID_RESERVATION"),
                stop,
                started,
            )
            .await?;
            return Ok(false);
        };
        let assignment = reserved
            .assignment(claim)
            .map_err(|_| sqlx::Error::Protocol("Invalid coverage assignment".into()))?;
        sqlx::query(
            "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
             SELECT gen_random_uuid()::text,$1,w.coverage_key,w.kind,w.input,true
             FROM jsonb_to_recordset($2) AS w(coverage_key text,kind text,input jsonb)",
        )
        .bind(&claim.job_id)
        .bind(json!(workload))
        .execute(&mut *tx)
        .await?;
        let result = assignment.correlate(json!({
            "workKind":"COVERAGE_PLAN","status":"COMPLETE","error":null,
            "assessment":{
                "coverage":{"required":["plan"],"assessed":["plan"]},
                "rules":[],"grade":null,"humanPolicy":null,"limitations":[]
            }
        }));
        if *stop.borrow()
            || !record(&mut tx, &reserved.id, worker, claim.lease_token, &result).await?
        {
            return Ok(false);
        }
        let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1,$2,$3,$4)")
            .bind(&claim.job_id)
            .bind(worker)
            .bind(claim.lease_token)
            .bind(&plan.plan_sha256)
            .fetch_one(&mut *tx)
            .await?;
        if sealed && !*stop.borrow() {
            tx.commit().await?;
            return Ok(true);
        }
        Ok(false)
    }

    async fn finish(
        &self,
        claim: &Claim,
        worker: &str,
        publication: &Publication,
        stop: &watch::Receiver<bool>,
        started: Instant,
    ) -> Result<(), sqlx::Error> {
        if *stop.borrow() {
            return Ok(());
        }
        let audit: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
            .fetch_one(&self.pool)
            .await?;
        let result = self
            .finish_once(claim, worker, &audit, publication, stop)
            .await;
        let ended = if result.as_ref().is_err_and(retryable)
            && !*stop.borrow()
            && self.heartbeat(claim, worker).await?
        {
            self.finish_once(claim, worker, &audit, publication, stop)
                .await?
        } else {
            result?
        };
        if ended && let Some(observe) = &self.observe {
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let error_code = if publication.status == "COMPLETE" {
                None
            } else {
                publication.evidence["limitations"][0]
                    .as_str()
                    .or(Some(publication.status))
            };
            observe.log_job_event(
                &claim.job_id,
                "audit",
                publication.status,
                Some(elapsed),
                error_code,
            );
            observe.record_job_outcome("audit", publication.status);
        }
        Ok(())
    }

    async fn finish_once(
        &self,
        claim: &Claim,
        worker: &str,
        audit: &str,
        publication: &Publication,
        stop: &watch::Receiver<bool>,
    ) -> Result<bool, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        if *stop.borrow() {
            return Ok(false);
        }
        let result = async {
            if let Some((unit, payload)) = &publication.rubric_work {
                sqlx::query("SELECT 1 FROM c2gm.runs WHERE run_id=$1 FOR UPDATE")
                    .bind(&claim.run_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("SELECT 1 FROM c2gm.submissions WHERE submission_id=$1 FOR UPDATE")
                    .bind(&claim.submission_id)
                    .execute(&mut *tx)
                    .await?;
                if *stop.borrow()
                    || !record(&mut tx, unit, worker, claim.lease_token, payload).await?
                {
                    return Ok(false);
                }
            }
            let supersedes = if claim.kind == "REPROCESS" {
                sqlx::query_scalar::<_, String>(
                    "SELECT audit_id::text FROM c2gm.audits WHERE submission_id=$1
                     ORDER BY created_at DESC,audit_id DESC LIMIT 1",
                )
                .bind(&claim.submission_id)
                .fetch_optional(&mut *tx)
                .await?
            } else {
                None
            };
            let ended = sqlx::query_scalar::<_, bool>(
                "SELECT c2gm.finish_audit($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            )
            .bind(&claim.job_id)
            .bind(worker)
            .bind(claim.lease_token)
            .bind(audit)
            .bind(publication.status)
            .bind(&publication.faults)
            .bind((!publication.grade.is_null()).then_some(&publication.grade))
            .bind(&publication.evidence)
            .bind(supersedes)
            .fetch_one(&mut *tx)
            .await?;
            if ended && claim.kind != "REPROCESS" && !*stop.borrow() {
                apply_job_ending(
                    &mut tx,
                    &claim.run_id,
                    Some(&claim.submission_id),
                    self.timing.recovery_limit,
                )
                .await?;
            }
            Ok::<bool, sqlx::Error>(ended)
        }
        .await;
        match result {
            Ok(true) if !*stop.borrow() => {
                tx.commit().await?;
                Ok(true)
            }
            Ok(_) => {
                tx.rollback().await?;
                Ok(false)
            }
            Err(error) => {
                tx.rollback().await?;
                Err(error)
            }
        }
    }
}

async fn evaluate_human(assignment: &WorkAssignment, stop: watch::Receiver<bool>) -> Value {
    let Ok(request) = assignment.human_policy_request() else {
        return assignment.failure("INVALID_WORK_INPUT");
    };
    match UnavailableHumanPolicy.predict(&request, stop).await {
        Ok(distribution) => human_policy_payload(assignment, distribution)
            .unwrap_or_else(|_| assignment.failure("EVALUATION_FAILED")),
        Err(reason) => assignment.failure(reason.code()),
    }
}

fn human_policy_payload(
    assignment: &WorkAssignment,
    distribution: HumanPolicyDistribution,
) -> Result<Value, EvaluationFailure> {
    let policy = distribution.probabilities;
    policy.validate().map_err(|_| EvaluationFailure)?;
    let full = policy.coverage == PolicyCoverage::Full;
    let retained_mass = policy
        .moves
        .iter()
        .map(|entry| entry.probability)
        .sum::<f64>();
    if !distribution.full_mass.is_finite()
        || (distribution.full_mass - 1.0).abs() > 1e-6
        || !(0.0..=1.0).contains(&distribution.top_k_mass)
        || (!full && (distribution.top_k_mass - retained_mass).abs() > 1e-6)
    {
        return Err(EvaluationFailure);
    }
    let (status, assessed, limitations) = if full {
        ("COMPLETE", json!(["human-policy"]), json!([]))
    } else {
        ("PARTIAL", json!([]), json!(["TOP_K_ONLY"]))
    };
    let payload = assignment.correlate(json!({
        "workKind":"HUMAN_POLICY","status":status,"error":null,
        "assessment":{"coverage":{"required":["human-policy"],"assessed":assessed},
          "rules":[],"grade":null,"humanPolicy":policy,"limitations":limitations}
    }));
    let result = serde_json::from_value(payload).map_err(|_| EvaluationFailure)?;
    assignment.checked_payload(UnitResult::Assessment(result))
}

struct PlanInput {
    snapshot: Value,
    facts: Option<Value>,
    rules_version: Option<String>,
    budget: Option<Value>,
    input_sha256: String,
    manifest_sha256: String,
    max_work_units: usize,
    exercise: Option<Arc<AuthoredExercise>>,
}

impl PlanInput {
    fn plan(self, assessor: &impl Assessor) -> Result<Plan, PlanError> {
        let snapshot =
            serde_json::from_value(self.snapshot).map_err(|_| PlanError::InvalidSnapshot)?;
        if self.facts.is_some() && self.rules_version.as_deref() != Some(LEGALITY_RULES_VERSION) {
            return Err(PlanError::InvalidLegalityFacts);
        }
        let facts = self
            .facts
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| PlanError::InvalidLegalityFacts)?;
        let budget: WorkerBudget =
            serde_json::from_value(self.budget.ok_or(PlanError::InvalidJobSettings)?)
                .map_err(|_| PlanError::InvalidJobSettings)?;
        let exercise = self
            .exercise
            .as_deref()
            .and_then(|exercise| assessor.prepare(exercise, &snapshot, &self.manifest_sha256));
        let assessment = exercise.as_ref().map(|prepared| ExerciseAssessment {
            rubric_sha256: &prepared.rubric_sha256,
            required_replies: &prepared.required_replies,
            required_human_policy: prepared.required_human_policy.as_ref(),
        });
        plan(
            PlanSource {
                snapshot: &snapshot,
                snapshot_sha256: &self.input_sha256,
                evaluator_manifest_sha256: &self.manifest_sha256,
                budget: &budget,
                max_work_units: self.max_work_units,
            },
            facts.as_ref(),
            assessment.as_ref(),
        )
    }
}

impl WorkRow {
    fn assignment(&self, claim: &Claim) -> Result<WorkAssignment, EvaluationFailure> {
        let kind = match self.kind.as_str() {
            "COVERAGE_PLAN" => WorkKind::CoveragePlan,
            "ENTERED_NODE" => WorkKind::EnteredNode,
            "REQUIRED_REPLY" => WorkKind::RequiredReply,
            "RUBRIC" => WorkKind::Rubric,
            "HUMAN_POLICY" => WorkKind::HumanPolicy,
            _ => return Err(EvaluationFailure),
        };
        let descriptor = &self.input["descriptor"];
        let digest = work_input_sha256(&descriptor.to_string()).map_err(|_| EvaluationFailure)?;
        if descriptor["kind"] != self.kind
            || descriptor["evaluatorManifestSha256"] != claim.manifest_sha256
            || self.input["workInputSha256"] != digest
        {
            return Err(EvaluationFailure);
        }
        Ok(WorkAssignment::new(
            kind,
            descriptor.clone(),
            json!({
                "schemaVersion":"2.0.0",
                "jobId":claim.job_id,
                "workUnitId":self.id,
                "submissionId":claim.submission_id,
                "inputSha256":claim.input_sha256,
                "workInputSha256":digest,
                "evaluatorManifestSha256":claim.manifest_sha256,
                "leaseToken":claim.lease_token,
                "coverageKey":self.coverage_key,
            }),
        ))
    }
}

fn covered(payload: &Value) -> bool {
    matches!(payload["status"].as_str(), Some("COMPLETE" | "TERMINAL"))
}

async fn record(
    conn: &mut PgConnection,
    unit: &str,
    worker: &str,
    token: i64,
    payload: &Value,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT c2gm.record_work($1,$2,$3,$4,$5)")
        .bind(unit)
        .bind(worker)
        .bind(token)
        .bind(payload["status"].as_str())
        .bind(payload)
        .fetch_one(conn)
        .await
}

async fn stopped(signal: &mut watch::Receiver<bool>) {
    let _ = signal.wait_for(|stop| *stop).await;
}

fn log_database_error(error: &sqlx::Error) {
    let code = error.as_database_error().and_then(|db| db.code());
    eprintln!(
        "Audit worker database operation failed ({})",
        code.as_deref().unwrap_or("connection")
    );
}

#[cfg(test)]
mod human_policy_tests {
    use super::*;
    use chess2gm_contracts::evidence::{HumanPolicyV2, PolicyMove};

    const FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn assignment() -> WorkAssignment {
        WorkAssignment::new(
            WorkKind::HumanPolicy,
            json!({
                "fen":FEN,"rootFen":FEN,"movesFromRoot":[],
                "history":{"startFen":FEN,"moves":[],"completeness":"PARTIAL"},
                "inference":{
                    "orderedModelFens":[FEN],"availablePriorPlies":0,
                    "ratings":{"sourceScale":"LICHESS","timeControl":"15+10","selfRating":null,"opponentRating":1700},
                    "modelSha256":"a".repeat(64),"preprocessingVersion":"fixture-1","outputKind":"RAW_POLICY"
                }
            }),
            json!({
                "schemaVersion":"2.0.0","jobId":"job","workUnitId":"unit","submissionId":"submission",
                "inputSha256":"b".repeat(64),"workInputSha256":"c".repeat(64),
                "evaluatorManifestSha256":"d".repeat(64),"leaseToken":1,"coverageKey":"human"
            }),
        )
    }

    #[test]
    fn request_preserves_source_ratings_and_separate_history_inputs() {
        let request = assignment().human_policy_request().unwrap();
        assert_eq!(request.ratings.source_scale, "LICHESS");
        assert_eq!(request.ratings.time_control.as_deref(), Some("15+10"));
        assert!(request.ratings.self_rating.is_none());
        assert_eq!(request.ratings.opponent_rating.unwrap().get(), 1700);
        assert_eq!(request.rules_history.completeness, "PARTIAL");
        assert_eq!(request.ordered_model_fens, [FEN]);
        assert_eq!(request.available_prior_plies.get(), 0);
        assert_eq!(request.model_sha256, "a".repeat(64));
        assert_eq!(request.preprocessing_version, "fixture-1");
    }

    #[test]
    fn top_k_mass_remains_partial_and_is_not_renormalized() {
        let output = HumanPolicyDistribution {
            probabilities: HumanPolicyV2 {
                coverage: PolicyCoverage::TopK,
                moves: vec![PolicyMove {
                    r#move: "e2e4".into(),
                    probability: 0.75,
                }],
            },
            full_mass: 1.0,
            top_k_mass: 0.75,
        };
        let packet = human_policy_payload(&assignment(), output).unwrap();
        assert_eq!(packet["status"], "PARTIAL");
        assert_eq!(
            packet["assessment"]["humanPolicy"]["moves"][0]["probability"],
            0.75
        );
        assert_eq!(packet["assessment"]["coverage"]["assessed"], json!([]));
    }
}
