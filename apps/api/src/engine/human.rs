use std::future::Future;

use chess2gm_contracts::{evidence::HumanPolicyV2, worker::HumanPolicyRequestV2};
use tokio::sync::watch;

pub struct HumanPolicyDistribution {
    pub probabilities: HumanPolicyV2,
    pub full_mass: f64,
    pub top_k_mass: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanPolicyUnavailable {
    CapabilityUnavailable,
}

impl HumanPolicyUnavailable {
    pub const fn code(self) -> &'static str {
        match self {
            Self::CapabilityUnavailable => "CAPABILITY_UNAVAILABLE",
        }
    }
}

pub trait HumanPolicy: Send + Sync {
    fn predict(
        &self,
        request: &HumanPolicyRequestV2,
        stop: watch::Receiver<bool>,
    ) -> impl Future<Output = Result<HumanPolicyDistribution, HumanPolicyUnavailable>> + Send;
}

pub struct UnavailableHumanPolicy;

impl HumanPolicy for UnavailableHumanPolicy {
    async fn predict(
        &self,
        _: &HumanPolicyRequestV2,
        _: watch::Receiver<bool>,
    ) -> Result<HumanPolicyDistribution, HumanPolicyUnavailable> {
        Err(HumanPolicyUnavailable::CapabilityUnavailable)
    }
}
