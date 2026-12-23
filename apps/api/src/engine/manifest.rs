use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use chess2gm_contracts::worker::WorkerBudget;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{grading::detectors::DetectorRegistry, storage::manifests::bind_detector_manifest};

const ENGINE_LOCK: &str = include_str!("../../engine.lock.json");
const DIGEST_DOMAIN: &[u8] = b"chess2gm.evaluator-manifest.v1\n";

pub struct VerifiedEngine {
    binary: PathBuf,
    network: PathBuf,
    descriptor: Value,
    manifest_sha256: String,
    engine_only_manifest_sha256: String,
}

impl VerifiedEngine {
    pub fn open(binary: &Path) -> Result<Self, VerificationError> {
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return Err(VerificationError::UnsupportedTarget);
        }
        Self::open_locked(binary, ENGINE_LOCK)
    }

    #[doc(hidden)]
    pub fn open_locked_for_test(binary: &Path, lock: &str) -> Result<Self, VerificationError> {
        Self::open_locked(binary, lock)
    }

    pub fn binary(&self) -> &Path {
        &self.binary
    }

    pub fn network(&self) -> &Path {
        &self.network
    }

    pub fn descriptor(&self) -> &Value {
        &self.descriptor
    }

    pub fn manifest_sha256(&self) -> &str {
        &self.manifest_sha256
    }

    pub(crate) fn accepts_objective_manifest(&self, digest: &str) -> bool {
        digest == self.manifest_sha256 || digest == self.engine_only_manifest_sha256
    }

    pub fn with_detectors(
        mut self,
        registry: &DetectorRegistry,
    ) -> Result<Self, VerificationError> {
        bind_detector_manifest(&mut self.descriptor, registry);
        self.manifest_sha256 = manifest_digest(&self.descriptor)?;
        Ok(self)
    }

    pub fn with_rubric_assessment(
        mut self,
        registry: &DetectorRegistry,
    ) -> Result<Self, VerificationError> {
        self.descriptor["rubricAssessmentVersion"] = Value::String("1".into());
        self.with_detectors(registry)
    }

    fn open_locked(binary: &Path, lock: &str) -> Result<Self, VerificationError> {
        let descriptor: Value =
            serde_json::from_str(lock).map_err(|_| VerificationError::InvalidLock)?;
        let manifest_sha256 = manifest_digest(&descriptor)?;
        let budget: WorkerBudget = serde_json::from_value(descriptor["budget"].clone())
            .map_err(|_| VerificationError::InvalidLock)?;
        budget
            .validate()
            .map_err(|_| VerificationError::InvalidLock)?;
        let network_name = descriptor["network"]["name"]
            .as_str()
            .filter(|name| {
                !name.is_empty() && !name.contains(['/', '\\']) && *name != "." && *name != ".."
            })
            .ok_or(VerificationError::InvalidLock)?;
        let binary =
            fs::canonicalize(binary).map_err(|error| unreadable(error, Artifact::Binary))?;
        let network = binary.with_file_name(network_name);
        verify_file(&binary, &descriptor["binary"], Artifact::Binary)?;
        verify_file(&network, &descriptor["network"], Artifact::Network)?;
        Ok(Self {
            binary,
            network,
            descriptor,
            engine_only_manifest_sha256: manifest_sha256.clone(),
            manifest_sha256,
        })
    }
}

pub(crate) fn manifest_digest(descriptor: &Value) -> Result<String, VerificationError> {
    let canonical = serde_json::to_vec(descriptor).map_err(|_| VerificationError::InvalidLock)?;
    let mut digest = Sha256::new();
    digest.update(DIGEST_DOMAIN);
    digest.update(canonical);
    Ok(format!("{:x}", digest.finalize()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Artifact {
    Binary,
    Network,
}

#[derive(Debug, PartialEq, Eq)]
pub enum VerificationError {
    UnsupportedTarget,
    InvalidLock,
    Missing(Artifact),
    Unreadable(Artifact),
    Mismatch(Artifact),
}

fn verify_file(path: &Path, pin: &Value, artifact: Artifact) -> Result<(), VerificationError> {
    use VerificationError::{InvalidLock, Mismatch};

    let expected_sha = pin["sha256"]
        .as_str()
        .filter(|sha| {
            sha.len() == 64
                && sha
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or(InvalidLock)?;
    let expected_size = pin["bytes"]
        .as_u64()
        .filter(|size| *size != 0)
        .ok_or(InvalidLock)?;
    let metadata = fs::metadata(path).map_err(|error| unreadable(error, artifact))?;
    if !metadata.is_file() || metadata.len() != expected_size {
        return Err(Mismatch(artifact));
    }
    let mut file = File::open(path).map_err(|error| unreadable(error, artifact))?;
    let mut buffer = [0; 64 * 1024];
    let mut sha = Sha256::new();
    let mut size = 0;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| unreadable(error, artifact))?;
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > expected_size {
            return Err(Mismatch(artifact));
        }
        sha.update(&buffer[..read]);
    }
    if size != expected_size || format!("{:x}", sha.finalize()) != expected_sha {
        return Err(Mismatch(artifact));
    }
    Ok(())
}

fn unreadable(error: io::Error, artifact: Artifact) -> VerificationError {
    if error.kind() == io::ErrorKind::NotFound {
        VerificationError::Missing(artifact)
    } else {
        VerificationError::Unreadable(artifact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new() -> Self {
            let mut random = [0; 16];
            getrandom::fill(&mut random).unwrap();
            let path = std::env::temp_dir().join(format!(
                "chess2gm-engine-{:032x}",
                u128::from_ne_bytes(random)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture() -> (Sandbox, PathBuf, PathBuf, String) {
        let root = Sandbox::new();
        let binary = root.0.join("engine");
        let network = root.0.join("network.nnue");
        fs::write(&binary, b"engine-v1").unwrap();
        fs::write(&network, b"network-v1").unwrap();
        let lock = json!({
            "binary":{"sha256":format!("{:x}", Sha256::digest(b"engine-v1")),"bytes":9},
            "network":{"name":"network.nnue","sha256":format!("{:x}", Sha256::digest(b"network-v1")),"bytes":10},
            "uci":{"UCI_Chess960":false},
            "budget":{"timeMs":500,"nodes":100000,"threads":1,"hashMiB":16,"multiPv":1}
        }).to_string();
        (root, binary, network, lock)
    }

    #[test]
    fn locks_the_digest_to_the_artifacts_options_and_budget() {
        let (_root, binary, network, lock) = fixture();
        let verified = VerifiedEngine::open_locked(&binary, &lock).unwrap();
        assert_eq!(verified.binary(), fs::canonicalize(&binary).unwrap());
        assert_eq!(verified.network(), fs::canonicalize(&network).unwrap());
        let reformatted = serde_json::to_string_pretty(verified.descriptor()).unwrap();
        assert_eq!(
            VerifiedEngine::open_locked(&binary, &reformatted)
                .unwrap()
                .manifest_sha256(),
            verified.manifest_sha256()
        );
        let altered = lock.replace("100000", "200000");
        assert_ne!(
            VerifiedEngine::open_locked(&binary, &altered)
                .unwrap()
                .manifest_sha256(),
            verified.manifest_sha256()
        );
        let altered_timeout = lock.replace("\"timeMs\":500", "\"timeMs\":5000");
        assert_ne!(
            VerifiedEngine::open_locked(&binary, &altered_timeout)
                .unwrap()
                .manifest_sha256(),
            verified.manifest_sha256()
        );
    }

    #[test]
    fn refuses_missing_or_modified_parts() {
        let (_root, binary, network, lock) = fixture();
        fs::write(&binary, b"engine-v2").unwrap();
        assert!(matches!(
            VerifiedEngine::open_locked(&binary, &lock),
            Err(VerificationError::Mismatch(Artifact::Binary))
        ));
        fs::remove_file(&binary).unwrap();
        assert!(matches!(
            VerifiedEngine::open_locked(&binary, &lock),
            Err(VerificationError::Missing(Artifact::Binary))
        ));
        fs::write(&binary, b"engine-v1").unwrap();
        fs::write(&network, b"network-v2").unwrap();
        assert!(matches!(
            VerifiedEngine::open_locked(&binary, &lock),
            Err(VerificationError::Mismatch(Artifact::Network))
        ));
        fs::remove_file(&network).unwrap();
        assert!(matches!(
            VerifiedEngine::open_locked(&binary, &lock),
            Err(VerificationError::Missing(Artifact::Network))
        ));
    }

    #[tokio::test]
    #[ignore = "Requires the disposable PostgreSQL fixture: npm run test:postgres"]
    async fn registration_keeps_the_descriptor_immutable() {
        let pool = sqlx::PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
        crate::storage::migrate(&pool).await.unwrap();
        let repository = crate::storage::Repository::new(pool.clone(), 1, 4, 64).unwrap();
        let (_root, binary, _network, lock) = fixture();
        let verified = VerifiedEngine::open_locked(&binary, &lock).unwrap();
        assert!(
            repository
                .register_engine_manifest(&verified)
                .await
                .unwrap()
        );
        assert!(
            repository
                .register_engine_manifest(&verified)
                .await
                .unwrap()
        );
        let changed =
            VerifiedEngine::open_locked(&binary, &lock.replace("100000", "200000")).unwrap();
        sqlx::query(
            "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')",
        )
        .bind(changed.manifest_sha256())
        .execute(&pool)
        .await
        .unwrap();
        assert!(!repository.register_engine_manifest(&changed).await.unwrap());
        let retained: Value = sqlx::query_scalar(
            "SELECT descriptor FROM c2gm.evaluator_manifests WHERE manifest_sha256=$1",
        )
        .bind(changed.manifest_sha256())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(retained, json!({}));
    }

    #[test]
    fn detector_versions_are_part_of_the_evaluator_manifest() {
        use crate::grading::detectors::forcing_reply::ForcingReply;
        use crate::grading::{
            detectors::{Applicability, Detection, Detector, DetectorRegistry},
            facts::Facts,
            rubric::RubricV2,
        };
        use std::{
            num::{NonZeroU32, NonZeroUsize},
            sync::Arc,
            time::Duration,
        };

        struct Fixture(&'static str);
        impl Detector for Fixture {
            fn id(&self) -> &'static str {
                "fixture-rule"
            }
            fn family(&self) -> &'static str {
                "FIXTURE"
            }
            fn version(&self) -> &'static str {
                self.0
            }
            fn source_ids(&self) -> &'static [&'static str] {
                &["SYNTHETIC_FIXTURE"]
            }
            fn applicable(&self, _: &Facts, _: &str, _: &str) -> Applicability {
                Applicability::NotAssessed("FIXTURE_ONLY")
            }
            fn detect(
                &self,
                _: &Facts,
                _: Option<&RubricV2>,
            ) -> Result<Vec<Detection>, &'static str> {
                Ok(Vec::new())
            }
        }

        let registry = |entries| {
            DetectorRegistry::new(entries, NonZeroUsize::MIN, Duration::from_secs(1)).unwrap()
        };
        let (_root, binary, _, lock) = fixture();
        let base = VerifiedEngine::open_locked(&binary, &lock).unwrap();
        let empty = VerifiedEngine::open_locked(&binary, &lock)
            .unwrap()
            .with_detectors(&registry(Vec::new()))
            .unwrap();
        assert_eq!(base.manifest_sha256(), empty.manifest_sha256());
        let first = VerifiedEngine::open_locked(&binary, &lock)
            .unwrap()
            .with_detectors(&registry(vec![Arc::new(Fixture("1"))]))
            .unwrap();
        let second = VerifiedEngine::open_locked(&binary, &lock)
            .unwrap()
            .with_detectors(&registry(vec![Arc::new(Fixture("2"))]))
            .unwrap();
        assert_ne!(first.manifest_sha256(), second.manifest_sha256());
        assert_eq!(second.descriptor()["detectors"][0]["version"], "2");
        assert_eq!(second.descriptor()["binary"], base.descriptor()["binary"]);
        let with_margin = |margin| {
            VerifiedEngine::open_locked(&binary, &lock)
                .unwrap()
                .with_detectors(&registry(vec![Arc::new(ForcingReply::new(
                    NonZeroU32::new(margin).unwrap(),
                ))]))
                .unwrap()
        };
        let first = with_margin(140);
        let second = with_margin(141);
        assert_ne!(first.manifest_sha256(), second.manifest_sha256());
        assert_eq!(
            first.descriptor()["detectors"][0]["parameters"]["marginCp"],
            140
        );
    }
}
