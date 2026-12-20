use chess2gm_api::audit::planner::{ExerciseAssessment, PlanSource, WorkKind, plan};
use chess2gm_contracts::{training::TrainingSnapshot, worker::WorkerBudget};
use serde_json::{Value, json};
use sqlx::PgPool;

pub async fn populate_fixture_plan(pool: &PgPool, job: &str) -> String {
    let (tree, facts, input_digest, evaluator, max_units): (
        Value,
        Option<Value>,
        String,
        String,
        i32,
    ) = sqlx::query_as(
        "SELECT s.snapshot,l.facts,j.input_sha256::text,j.manifest_sha256::text,j.max_work_units
         FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
         LEFT JOIN c2gm.submission_legality l USING(submission_id) WHERE j.job_id=$1",
    )
    .bind(job)
    .fetch_one(pool)
    .await
    .unwrap();
    let tree: TrainingSnapshot = serde_json::from_value(tree).unwrap();
    let facts = facts.map(|value| serde_json::from_value(value).unwrap());
    let budget: WorkerBudget = serde_json::from_value(
        json!({"timeMs":1000,"nodes":1000,"threads":1,"hashMiB":16,"multiPv":1}),
    )
    .unwrap();
    let rubric = "f".repeat(64);
    let exercise = ExerciseAssessment {
        rubric_sha256: &rubric,
        required_replies: &[],
        required_human_policy: None,
    };
    let job_plan = plan(
        PlanSource {
            snapshot: &tree,
            snapshot_sha256: &input_digest,
            evaluator_manifest_sha256: &evaluator,
            budget: &budget,
            max_work_units: max_units as usize,
        },
        facts.as_ref(),
        Some(&exercise),
    )
    .unwrap();
    let reserved = job_plan
        .units
        .iter()
        .find(|unit| unit.kind() == WorkKind::CoveragePlan)
        .unwrap();
    let actual: Value =
        sqlx::query_scalar("SELECT input FROM c2gm.work_units WHERE job_id=$1 AND coverage_key=$2")
            .bind(job)
            .bind(&reserved.coverage_key)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(actual, job_plan.unit_input(reserved));
    for unit in job_plan
        .units
        .iter()
        .filter(|unit| unit.kind() != WorkKind::CoveragePlan)
    {
        sqlx::query("INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
                     VALUES(gen_random_uuid()::text,$1,$2,$3,$4,true) ON CONFLICT(job_id,coverage_key) DO NOTHING")
            .bind(job).bind(&unit.coverage_key).bind(unit.kind().as_str()).bind(job_plan.unit_input(unit))
            .execute(pool).await.unwrap();
    }
    job_plan.plan_sha256
}
