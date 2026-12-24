use super::{Repository, StorageError};
use crate::{engine::manifest::VerifiedEngine, grading::detectors::DetectorRegistry};
use serde_json::Value;
use sqlx::PgConnection;

impl Repository {
    pub async fn register_engine_manifest(
        &self,
        engine: &VerifiedEngine,
    ) -> Result<bool, StorageError> {
        sqlx::query(
            "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,$2)
             ON CONFLICT (manifest_sha256) DO NOTHING",
        )
        .bind(engine.manifest_sha256())
        .bind(engine.descriptor())
        .execute(self.pool())
        .await?;
        Ok(sqlx::query_scalar(
            "SELECT descriptor=$2 FROM c2gm.evaluator_manifests WHERE manifest_sha256=$1",
        )
        .bind(engine.manifest_sha256())
        .bind(engine.descriptor())
        .fetch_one(self.pool())
        .await?)
    }

    pub fn with_default_manifest(mut self, sha256: &str) -> Result<Self, StorageError> {
        if sha256.len() != 64
            || !sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(StorageError::Invalid("INVALID_EVALUATOR_MANIFEST_SHA256"));
        }
        self.default_manifest = Some(sha256.into());
        Ok(self)
    }

    pub(super) async fn current_for(
        &self,
        connection: &mut PgConnection,
        run_id: &str,
    ) -> Result<String, StorageError> {
        let configured = self
            .default_manifest
            .as_deref()
            .ok_or(StorageError::EvaluatorUnavailable)?;
        sqlx::query_scalar(
            "SELECT m.manifest_sha256::text FROM c2gm.runs r
             JOIN c2gm.evaluator_manifests m ON m.manifest_sha256=$2 WHERE r.run_id=$1",
        )
        .bind(run_id)
        .bind(configured)
        .fetch_optional(connection)
        .await?
        .ok_or(StorageError::EvaluatorUnavailable)
    }
}

pub(crate) fn bind_detector_manifest(descriptor: &mut Value, registry: &DetectorRegistry) {
    let entries = registry.manifest_entries();
    if entries.is_empty() {
        if let Some(fields) = descriptor.as_object_mut() {
            fields.remove("detectors");
        }
    } else {
        descriptor["detectors"] = Value::Array(entries);
    }
}
