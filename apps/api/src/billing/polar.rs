use crate::identity::BoxFuture;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct CreateCheckoutInput {
    pub account_id: String,
    pub plan_key: String,
    pub polar_product_id: String,
    pub polar_customer_id: Option<String>,
    pub success_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PolarCheckoutResponse {
    pub polar_checkout_id: String,
    pub checkout_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillingError {
    Unavailable,
    Rejected,
}

pub trait BillingPort: Send + Sync {
    fn create_checkout<'a>(
        &'a self,
        input: CreateCheckoutInput,
    ) -> BoxFuture<'a, Result<PolarCheckoutResponse, BillingError>>;

    fn create_customer_portal<'a>(
        &'a self,
        polar_customer_id: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>>;
}

#[derive(Clone)]
pub struct HttpPolarClient {
    access_token: String,
    api_base: String,
    http: reqwest::Client,
}

impl HttpPolarClient {
    pub fn new(access_token: String, api_base: Option<String>) -> Result<Self, &'static str> {
        if access_token.trim().is_empty() {
            return Err("POLAR_ACCESS_TOKEN cannot be empty");
        }
        let base = api_base
            .unwrap_or_else(|| "https://api.polar.sh/v1".to_owned())
            .trim_end_matches('/')
            .to_owned();
        let parsed_base = url::Url::parse(&base).map_err(|_| "POLAR_INVALID_API_BASE")?;
        let is_loopback = parsed_base.host_str().is_some_and(|h| {
            let bare = h.trim_matches(['[', ']']);
            bare.eq_ignore_ascii_case("localhost")
                || bare
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        });
        if parsed_base.scheme() != "https" && !(parsed_base.scheme() == "http" && is_loopback) {
            return Err("POLAR_HTTPS_REQUIRED");
        }
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "POLAR_HTTP_CLIENT_FAILED")?;
        Ok(Self {
            access_token,
            api_base: base,
            http,
        })
    }
}

impl BillingPort for HttpPolarClient {
    fn create_checkout<'a>(
        &'a self,
        input: CreateCheckoutInput,
    ) -> BoxFuture<'a, Result<PolarCheckoutResponse, BillingError>> {
        Box::pin(async move {
            #[derive(Deserialize)]
            struct Resp {
                id: String,
                url: String,
            }
            let mut body = json!({
                "products": [input.polar_product_id],
                "external_customer_id": input.account_id,
                "metadata": {
                    "account_id": input.account_id,
                    "plan_key": input.plan_key,
                }
            });
            if let Some(cid) = input.polar_customer_id {
                body["customer_id"] = json!(cid);
            }
            if let Some(url) = input.success_url {
                body["success_url"] = json!(url);
            }

            let res = self
                .http
                .post(format!("{}/checkouts/", self.api_base))
                .bearer_auth(&self.access_token)
                .json(&body)
                .send()
                .await
                .map_err(|_| BillingError::Unavailable)?;

            if !res.status().is_success() {
                return Err(if res.status().is_server_error() {
                    BillingError::Unavailable
                } else {
                    BillingError::Rejected
                });
            }
            let parsed: Resp = res.json().await.map_err(|_| BillingError::Unavailable)?;
            Ok(PolarCheckoutResponse {
                polar_checkout_id: parsed.id,
                checkout_url: parsed.url,
            })
        })
    }

    fn create_customer_portal<'a>(
        &'a self,
        polar_customer_id: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>> {
        let cid = polar_customer_id.to_owned();
        Box::pin(async move {
            #[derive(Deserialize)]
            struct Resp {
                customer_portal_url: String,
            }
            let res = self
                .http
                .post(format!("{}/customer-sessions/", self.api_base))
                .bearer_auth(&self.access_token)
                .json(&json!({ "customer_id": cid }))
                .send()
                .await
                .map_err(|_| BillingError::Unavailable)?;

            if !res.status().is_success() {
                return Err(if res.status().is_server_error() {
                    BillingError::Unavailable
                } else {
                    BillingError::Rejected
                });
            }
            let parsed: Resp = res.json().await.map_err(|_| BillingError::Unavailable)?;
            Ok(parsed.customer_portal_url)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polar_client_requires_https_for_non_loopback_endpoints() {
        assert!(HttpPolarClient::new("tok".into(), Some("http://polar.sh/v1".into())).is_err());
        assert!(
            HttpPolarClient::new("tok".into(), Some("http://127.0.0.1:8080/v1".into())).is_ok()
        );
        assert!(HttpPolarClient::new("tok".into(), None).is_ok());
    }
}
