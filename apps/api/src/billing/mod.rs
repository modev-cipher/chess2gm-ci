pub mod entitlements;
pub mod inbox;
pub mod polar;
pub mod webhook_verify;

use std::sync::Arc;

#[derive(Clone, Default)]
pub struct BillingConfig {
    pub webhook_secret: Option<String>,
    pub default_success_url: Option<String>,
    pub port: Option<Arc<dyn polar::BillingPort>>,
    pub product_monthly: Option<String>,
    pub product_annual: Option<String>,
}
