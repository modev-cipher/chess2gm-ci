use crate::{
    GuestConfig, HandoffCipher, LogRedactor, TrustedProxies, billing::webhook_verify::decode_whsec,
};
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::PathBuf,
    str::FromStr,
};
use subtle::ConstantTimeEq;
use url::Url;

#[derive(Clone)]
pub struct StartupConfig {
    pub is_prod: bool,
    pub address: SocketAddr,
    pub ttl_days: i32,
    pub allow_test_identity: bool,
    pub insecure_cookie: bool,
    pub trusted_proxies: TrustedProxies,
    pub handoff_cipher: HandoffCipher,
    pub log_redactor: LogRedactor,
    pub metrics_address: Option<SocketAddr>,
    pub guest: GuestConfig,
    pub database_url: Option<String>,
    pub engine_path: Option<PathBuf>,
    pub allow_degraded_engine: bool,
    pub webhook_secret: Option<String>,
    pub billing_disabled: bool,
}

pub fn validate_startup_config<F>(lookup: F) -> Result<StartupConfig, String>
where
    F: Fn(&str) -> Result<Option<String>, String>,
{
    let address: SocketAddr = lookup("CHESS2GM_BIND")?
        .map(|raw| raw.trim().to_owned())
        .unwrap_or_else(|| "127.0.0.1:3001".into())
        .parse()
        .map_err(|_| "CHESS2GM_BIND must be a valid socket address".to_owned())?;
    let ttl_days = i32::try_from(positive_lookup(&lookup, "CHESS2GM_GUEST_TTL_DAYS", 30)?)
        .map_err(|_| "CHESS2GM_GUEST_TTL_DAYS must be between 1 and 90".to_owned())?;

    let is_prod = is_production_env(lookup("CHESS2GM_ENV")?.as_deref())?;
    let non_local_bind = !address.ip().is_loopback();

    let allow_test_identity = bool_flag(&lookup, "CHESS2GM_TEST_IDENTITY")?;
    if allow_test_identity && (is_prod || non_local_bind) {
        return Err(
            "CHESS2GM_TEST_IDENTITY must not be enabled for non-local or production runs".into(),
        );
    }

    let insecure_cookie = match lookup("CHESS2GM_DEV_INSECURE_COOKIE")?.as_deref() {
        Some("1") if !non_local_bind && !is_prod => true,
        Some("0") | None => false,
        _ => {
            return Err(
                "CHESS2GM_DEV_INSECURE_COOKIE requires a loopback development bind and a value of 0 or 1"
                    .into(),
            );
        }
    };

    let allow_degraded_engine = bool_flag(&lookup, "CHESS2GM_ALLOW_DEGRADED_ENGINE")?;
    let billing_disabled = bool_flag(&lookup, "CHESS2GM_BILLING_DISABLED")?;
    let metrics_allow_nonlocal = bool_flag(&lookup, "CHESS2GM_METRICS_ALLOW_NONLOCAL")?;

    let trusted_proxies =
        TrustedProxies::from_csv(&lookup("CHESS2GM_TRUSTED_PROXIES")?.unwrap_or_default())
            .map_err(|code| format!("invalid CHESS2GM_TRUSTED_PROXIES configuration: {code}"))?;

    let handoff_hex = lookup("CHESS2GM_HANDOFF_KEY_HEX")?;
    let handoff_key_bytes = match handoff_hex.as_deref() {
        Some(hex) if !hex.trim().is_empty() => {
            Some(decode_hex_key_32(hex).map_err(|err| format!("CHESS2GM_HANDOFF_KEY_HEX: {err}"))?)
        }
        _ if is_prod || non_local_bind => {
            return Err(
                "CHESS2GM_HANDOFF_KEY_HEX is required for non-local or production runs".into(),
            );
        }
        _ => None,
    };
    let handoff_cipher = match handoff_key_bytes {
        Some(bytes) => HandoffCipher::from_key_bytes(bytes).map_err(str::to_owned)?,
        None => HandoffCipher::ephemeral(),
    };

    let log_hmac_hex = lookup("CHESS2GM_LOG_HMAC_KEY_HEX")?;
    let log_hmac_key_bytes = match log_hmac_hex.as_deref() {
        Some(hex) if !hex.trim().is_empty() => Some(
            decode_hex_key_32(hex).map_err(|err| format!("CHESS2GM_LOG_HMAC_KEY_HEX: {err}"))?,
        ),
        _ if is_prod || non_local_bind => {
            return Err(
                "CHESS2GM_LOG_HMAC_KEY_HEX is required for non-local or production runs".into(),
            );
        }
        _ => None,
    };
    let log_redactor = match log_hmac_key_bytes {
        Some(ref bytes) => LogRedactor::from_key_bytes(bytes),
        None => LogRedactor::ephemeral(),
    };

    if is_prod {
        if let Some(handoff) = handoff_key_bytes
            && bool::from(handoff.as_slice().ct_eq(&[0u8; 32]))
        {
            return Err("CHESS2GM_HANDOFF_KEY_HEX must not be all zeros in production".into());
        }
        if let Some(log_hmac) = log_hmac_key_bytes
            && bool::from(log_hmac.as_slice().ct_eq(&[0u8; 32]))
        {
            return Err("CHESS2GM_LOG_HMAC_KEY_HEX must not be all zeros in production".into());
        }
        if let (Some(handoff), Some(log_hmac)) = (handoff_key_bytes, log_hmac_key_bytes)
            && bool::from(handoff.as_slice().ct_eq(log_hmac.as_slice()))
        {
            return Err(
                "CHESS2GM_HANDOFF_KEY_HEX and CHESS2GM_LOG_HMAC_KEY_HEX must be distinct in production"
                    .into(),
            );
        }
    }

    let metrics_address: Option<SocketAddr> =
        match lookup("CHESS2GM_METRICS_BIND")? {
            Some(raw) if raw.trim().eq_ignore_ascii_case("off") => None,
            Some(raw) => Some(raw.trim().parse().map_err(|_| {
                "CHESS2GM_METRICS_BIND must be a socket address or 'off'".to_owned()
            })?),
            None => Some(
                "127.0.0.1:9101"
                    .parse()
                    .expect("valid default metrics bind address"),
            ),
        };
    if is_prod
        && let Some(addr) = metrics_address
        && !addr.ip().is_loopback()
        && !metrics_allow_nonlocal
    {
        return Err(
            "CHESS2GM_METRICS_BIND must be loopback or 'off' in production unless CHESS2GM_METRICS_ALLOW_NONLOCAL=1"
                .into(),
        );
    }

    let origins = lookup("CHESS2GM_ALLOWED_ORIGINS")?.unwrap_or_default();
    let guest = GuestConfig::new(ttl_days, &origins, insecure_cookie).map_err(str::to_owned)?;
    if is_prod && !guest.has_allowed_origins() {
        return Err(
            "CHESS2GM_ALLOWED_ORIGINS must contain at least one valid https:// origin in production"
                .into(),
        );
    }

    let database_url = lookup("DATABASE_URL")?
        .map(|raw| raw.trim().to_owned())
        .filter(|raw| !raw.is_empty());
    if is_prod {
        reject_pg_connection_env_overrides(&lookup)?;
        let url = database_url
            .as_deref()
            .ok_or_else(|| "DATABASE_URL is required in production".to_owned())?;
        validate_database_url_for_production(url)?;

        let google_vars = [
            lookup("GOOGLE_CLIENT_ID")?,
            lookup("GOOGLE_CLIENT_SECRET")?,
            lookup("GOOGLE_REDIRECT_URI")?,
        ];
        let google_set = google_vars
            .iter()
            .filter(|v| v.as_deref().is_some_and(|s| !s.trim().is_empty()))
            .count();
        if google_set > 0 && google_set < 3 {
            return Err(
                "GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET, and GOOGLE_REDIRECT_URI must all be set together in production"
                    .into(),
            );
        }
    }

    let engine_path = lookup("CHESS2GM_ENGINE_PATH")?
        .filter(|raw| !raw.trim().is_empty())
        .map(PathBuf::from);
    if is_prod && !allow_degraded_engine && engine_path.is_none() {
        return Err(
            "CHESS2GM_ENGINE_PATH is required in production unless CHESS2GM_ALLOW_DEGRADED_ENGINE=1"
                .into(),
        );
    }

    let webhook_secret = lookup("POLAR_WEBHOOK_SECRET")?.filter(|raw| !raw.trim().is_empty());
    if let Some(ref sec) = webhook_secret {
        decode_whsec(sec).map_err(|_| {
            "POLAR_WEBHOOK_SECRET must be a valid whsec_<base64> secret (24..=64 bytes)".to_owned()
        })?;
    } else if is_prod && !billing_disabled {
        return Err(
            "POLAR_WEBHOOK_SECRET is required in production unless CHESS2GM_BILLING_DISABLED=1"
                .into(),
        );
    }

    Ok(StartupConfig {
        is_prod,
        address,
        ttl_days,
        allow_test_identity,
        insecure_cookie,
        trusted_proxies,
        handoff_cipher,
        log_redactor,
        metrics_address,
        guest,
        database_url,
        engine_path,
        allow_degraded_engine,
        webhook_secret,
        billing_disabled,
    })
}

pub fn decode_hex_key_32(raw: &str) -> Result<[u8; 32], &'static str> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 {
        return Err("key must be 64 hex characters");
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("INVALID_HEX_KEY");
    }
    let mut bytes = [0u8; 32];
    for (i, chunk) in trimmed.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|_| "INVALID_HEX_KEY")?;
        bytes[i] = u8::from_str_radix(s, 16).map_err(|_| "INVALID_HEX_KEY")?;
    }
    Ok(bytes)
}

pub fn positive_lookup<F>(lookup: &F, name: &str, default: i64) -> Result<i64, String>
where
    F: Fn(&str) -> Result<Option<String>, String>,
{
    match lookup(name)? {
        Some(value) => value
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|&value| value > 0)
            .ok_or_else(|| format!("{name} must be a positive integer")),
        None => Ok(default),
    }
}

pub fn database_url_from_env() -> Result<String, String> {
    database_url_from_lookup(|name| match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(format!("Invalid {name} encoding")),
    })
}

pub fn database_url_from_lookup<F>(lookup: F) -> Result<String, String>
where
    F: Fn(&str) -> Result<Option<String>, String>,
{
    let is_prod = is_production_env(lookup("CHESS2GM_ENV")?.as_deref())?;
    let url = lookup("DATABASE_URL")?
        .map(|raw| raw.trim().to_owned())
        .filter(|raw| !raw.is_empty())
        .ok_or_else(|| "DATABASE_URL must be set".to_owned())?;
    if is_prod {
        reject_pg_connection_env_overrides(&lookup)?;
        validate_database_url_for_production(&url)?;
    }
    Ok(url)
}

fn reject_pg_connection_env_overrides<F>(lookup: &F) -> Result<(), String>
where
    F: Fn(&str) -> Result<Option<String>, String>,
{
    for name in ["PGHOST", "PGHOSTADDR", "PGSSLMODE"] {
        if lookup(name)?.is_some_and(|raw| !raw.trim().is_empty()) {
            return Err(format!(
                "{name} must not be set in production; configure host and sslmode in DATABASE_URL"
            ));
        }
    }
    Ok(())
}

fn bool_flag<F>(lookup: &F, name: &str) -> Result<bool, String>
where
    F: Fn(&str) -> Result<Option<String>, String>,
{
    match lookup(name)?.as_deref() {
        Some("1") => Ok(true),
        Some("0") | None => Ok(false),
        Some(_) => Err(format!("{name} must be 0 or 1")),
    }
}

pub fn is_production_env(raw: Option<&str>) -> Result<bool, String> {
    match raw {
        None => Ok(false),
        Some(value) => {
            let env_name = value.trim();
            if env_name.eq_ignore_ascii_case("production") {
                Ok(true)
            } else if env_name.eq_ignore_ascii_case("development")
                || env_name.eq_ignore_ascii_case("test")
            {
                Ok(false)
            } else {
                Err("CHESS2GM_ENV must be unset, 'development', 'test', or 'production'".into())
            }
        }
    }
}

pub fn validate_database_url_for_production(raw_url: &str) -> Result<(), String> {
    let trimmed = raw_url.trim();
    let parsed = Url::parse(trimmed)
        .map_err(|_| "DATABASE_URL must be a valid postgres:// or postgresql:// URL".to_owned())?;
    if !matches!(parsed.scheme(), "postgres" | "postgresql") {
        return Err("DATABASE_URL must use the postgres:// or postgresql:// scheme".into());
    }
    let options = PgConnectOptions::from_str(trimmed)
        .map_err(|_| "DATABASE_URL must be a valid postgres:// or postgresql:// URL".to_owned())?;

    let mut has_host = false;
    let mut requires_tls = false;
    if let Some(host) = parsed.host_str()
        && !host.is_empty()
    {
        has_host = true;
        if !is_loopback_db_host(host) {
            requires_tls = true;
        }
    }
    let opt_host = options.get_host();
    if !opt_host.is_empty() && !opt_host.starts_with('/') && !is_loopback_db_host(opt_host) {
        has_host = true;
        requires_tls = true;
    }
    if let Ok(env_hostaddr) = std::env::var("PGHOSTADDR") {
        for entry in env_hostaddr
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            has_host = true;
            if !is_loopback_db_host(entry) {
                requires_tls = true;
            }
        }
    }

    let mut sslmode_params = Vec::new();
    for (key, value) in parsed.query_pairs() {
        if key.eq_ignore_ascii_case("sslmode") || key.eq_ignore_ascii_case("ssl-mode") {
            sslmode_params.push((key.into_owned(), value.into_owned()));
        } else if key.eq_ignore_ascii_case("host") {
            for entry in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                has_host = true;
                if !entry.starts_with('/') && !is_loopback_db_host(entry) {
                    requires_tls = true;
                }
            }
        } else if key.eq_ignore_ascii_case("hostaddr") {
            for entry in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                has_host = true;
                if !is_loopback_db_host(entry) {
                    requires_tls = true;
                }
            }
        }
    }

    if !has_host {
        return Err("DATABASE_URL must specify a database host".into());
    }
    if sslmode_params.len() > 1 {
        return Err("DATABASE_URL must not specify conflicting sslmode parameters".into());
    }
    if requires_tls {
        let valid_parsed_tls = matches!(
            options.get_ssl_mode(),
            PgSslMode::Require | PgSslMode::VerifyCa | PgSslMode::VerifyFull
        );
        let valid_param_tls = sslmode_params.first().is_some_and(|(key, mode)| {
            key == "sslmode" && matches!(mode.as_str(), "require" | "verify-ca" | "verify-full")
        });
        if !valid_parsed_tls || !valid_param_tls {
            return Err(
                "DATABASE_URL must set sslmode=require, verify-ca, or verify-full for non-loopback hosts in production"
                    .into(),
            );
        }
    }
    Ok(())
}

fn is_loopback_db_host(raw: &str) -> bool {
    let host = raw.trim().trim_matches(['[', ']']);
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4 == Ipv4Addr::LOCALHOST,
        Ok(IpAddr::V6(v6)) => v6 == Ipv6Addr::LOCALHOST,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const VALID_KEY_A: &str = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
    const VALID_KEY_B: &str = "201f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201";
    const PLUS_PREFIXED_KEY_64: &str =
        "+102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
    const BAD_HEX_64: &str = "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
    const VALID_WHSEC: &str = "whsec_MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";

    fn from_map(map: &HashMap<&'static str, &'static str>) -> Result<StartupConfig, String> {
        validate_startup_config(|name| Ok(map.get(name).map(|&v| v.to_owned())))
    }

    fn valid_prod_map() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            ("CHESS2GM_ENV", "production"),
            ("CHESS2GM_BIND", "0.0.0.0:3001"),
            (
                "DATABASE_URL",
                "postgresql://app:s3cr3t@db.example.com:5432/chess2gm?sslmode=verify-full",
            ),
            ("CHESS2GM_HANDOFF_KEY_HEX", VALID_KEY_A),
            ("CHESS2GM_LOG_HMAC_KEY_HEX", VALID_KEY_B),
            ("CHESS2GM_ALLOWED_ORIGINS", "https://chess2gm.torkiv.com"),
            ("CHESS2GM_ENGINE_PATH", "/usr/local/bin/stockfish"),
            ("POLAR_WEBHOOK_SECRET", VALID_WHSEC),
            ("CHESS2GM_METRICS_BIND", "127.0.0.1:9101"),
        ])
    }

    #[test]
    fn dev_defaults_remain_permissive_when_env_unset_or_development() {
        for env_map in [
            HashMap::new(),
            HashMap::from([
                ("CHESS2GM_ENV", "development"),
                ("CHESS2GM_TEST_IDENTITY", "1"),
                ("CHESS2GM_DEV_INSECURE_COOKIE", "1"),
            ]),
            HashMap::from([("CHESS2GM_ENV", " Test "), ("CHESS2GM_TEST_IDENTITY", "0")]),
            HashMap::from([("CHESS2GM_ENV", "DEVELOPMENT")]),
        ] {
            let cfg = from_map(&env_map).expect("dev config should pass");
            assert!(!cfg.is_prod);
            assert_eq!(cfg.address, "127.0.0.1:3001".parse::<SocketAddr>().unwrap());
            assert_eq!(
                cfg.metrics_address,
                Some("127.0.0.1:9101".parse::<SocketAddr>().unwrap())
            );
            assert!(cfg.database_url.is_none());
            assert!(cfg.engine_path.is_none());
            assert!(cfg.webhook_secret.is_none());
            assert!(!cfg.allow_degraded_engine);
            assert!(!cfg.billing_disabled);
        }
    }

    #[test]
    fn rejects_unknown_env_and_non_binary_test_identity() {
        for bad_env in ["prod", "staging", "", "   ", "dev"] {
            let map = HashMap::from([("CHESS2GM_ENV", bad_env)]);
            let err = from_map(&map)
                .err()
                .unwrap_or_else(|| panic!("expected CHESS2GM_ENV={bad_env:?} to fail"));
            assert!(err.contains("CHESS2GM_ENV"), "{bad_env:?}: {err}");
        }

        for bad_flag in ["true", "yes", "", " 1"] {
            let map = HashMap::from([("CHESS2GM_TEST_IDENTITY", bad_flag)]);
            let err = from_map(&map)
                .err()
                .unwrap_or_else(|| panic!("expected CHESS2GM_TEST_IDENTITY={bad_flag:?} to fail"));
            assert!(
                err.contains("CHESS2GM_TEST_IDENTITY"),
                "{bad_flag:?}: {err}"
            );
        }
    }

    #[test]
    fn valid_production_config_passes_for_tls_modes_loopback_db_and_metrics_off() {
        let cfg = from_map(&valid_prod_map()).expect("valid production config");
        assert!(cfg.is_prod);
        assert!(!cfg.allow_test_identity);
        assert!(!cfg.insecure_cookie);
        assert!(cfg.guest.has_allowed_origins());
        assert_eq!(
            cfg.engine_path,
            Some(PathBuf::from("/usr/local/bin/stockfish"))
        );
        assert_eq!(cfg.webhook_secret.as_deref(), Some(VALID_WHSEC));

        for url in [
            "postgresql://app:pw@db.example.com:5432/chess2gm?sslmode=require",
            "postgresql://app:pw@db.example.com:5432/chess2gm?sslmode=verify-ca",
            "postgres://app:pw@db.example.com:5432/chess2gm?sslmode=verify-full",
            "postgresql://app:pw@127.0.0.1:5432/chess2gm",
            "postgresql://app:pw@[::1]:5432/chess2gm",
            "postgresql://app:pw@localhost:5432/chess2gm",
            "postgresql:///chess2gm?host=/var/run/postgresql",
            "postgresql://app:pw@127.0.0.1:5432/chess2gm?host=db.example.com&sslmode=require",
        ] {
            let mut map = valid_prod_map();
            map.insert("DATABASE_URL", url);
            assert!(from_map(&map).is_ok(), "expected DATABASE_URL ok: {url}");
        }

        for metrics in ["off", "OFF", "127.0.0.1:9101", "[::1]:9101"] {
            let mut map = valid_prod_map();
            map.insert("CHESS2GM_METRICS_BIND", metrics);
            assert!(
                from_map(&map).is_ok(),
                "expected metrics bind ok: {metrics}"
            );
        }

        let mut upper = valid_prod_map();
        upper.insert("CHESS2GM_ENV", "PRODUCTION");
        assert!(from_map(&upper).expect("PRODUCTION parsed").is_prod);
    }

    #[test]
    fn production_rejects_test_identity_and_insecure_cookie() {
        let mut map = valid_prod_map();
        map.insert("CHESS2GM_TEST_IDENTITY", "1");
        let err = from_map(&map).err().unwrap();
        assert!(err.contains("CHESS2GM_TEST_IDENTITY"), "{err}");

        let mut map = valid_prod_map();
        map.insert("CHESS2GM_DEV_INSECURE_COOKIE", "1");
        let err = from_map(&map).err().unwrap();
        assert!(err.contains("CHESS2GM_DEV_INSECURE_COOKIE"), "{err}");
    }

    #[test]
    fn production_validates_database_url_and_requires_tls_for_non_loopback_hosts() {
        let mut map = valid_prod_map();
        map.remove("DATABASE_URL");
        assert!(from_map(&map).err().unwrap().contains("DATABASE_URL"));

        for bad_url in [
            "",
            "   ",
            "not-a-url",
            "mysql://user:secret-pw@db.example.com/chess2gm?sslmode=require",
            "postgresql:///chess2gm",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?sslmode=disable",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?sslmode=allow",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?sslmode=prefer",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?sslmode=REQUIRE",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?SSLMODE=require",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?SsLmOdE=require",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?ssl-mode=disable",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?ssl-mode=require",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?sslmode=require&sslmode=disable",
            "postgresql://user:secret-pw@db.example.com:5432/chess2gm?sslmode=require&ssl-mode=disable",
            "postgresql://user:secret-pw@127.0.0.1:5432/chess2gm?sslmode=require&ssl-mode=disable",
            "postgresql://user:secret-pw@127.0.0.1:5432/chess2gm?host=db.example.com",
            "postgresql://user:secret-pw@localhost:5432/chess2gm?hostaddr=203.0.113.5",
            "postgresql://user:secret-pw@127.0.0.2:5432/chess2gm",
            "postgresql://user:secret-pw@localhost:5432/chess2gm?host=/var/run/postgresql,db.example.com",
        ] {
            let mut map = valid_prod_map();
            map.insert("DATABASE_URL", bad_url);
            let err = from_map(&map)
                .err()
                .unwrap_or_else(|| panic!("expected rejection for {bad_url}"));
            assert!(err.contains("DATABASE_URL"), "{bad_url}: {err}");
            assert!(
                !err.contains("secret-pw"),
                "error leaked DB credential for {bad_url}: {err}"
            );
        }
    }

    #[test]
    fn decode_hex_key_32_requires_exact_ascii_hex() {
        let decoded = decode_hex_key_32(VALID_KEY_A).expect("valid lowercase hex");
        assert_eq!(decoded[0], 0x01);
        assert_eq!(decoded[31], 0x20);
        assert_eq!(
            decode_hex_key_32(&format!(" {} ", VALID_KEY_A.to_ascii_uppercase()))
                .expect("valid padded uppercase hex"),
            decoded
        );

        let minus_prefixed = "-102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let mid_plus = "01+2030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let mid_space = "01 2030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        for bad in [
            "",
            "   ",
            "abcd",
            BAD_HEX_64,
            PLUS_PREFIXED_KEY_64,
            minus_prefixed,
            mid_plus,
            mid_space,
        ] {
            assert!(
                decode_hex_key_32(bad).is_err(),
                "expected decode_hex_key_32({bad:?}) to fail"
            );
        }
    }

    #[test]
    fn production_requires_valid_handoff_and_log_hmac_keys() {
        for key in ["CHESS2GM_HANDOFF_KEY_HEX", "CHESS2GM_LOG_HMAC_KEY_HEX"] {
            for value in [
                None,
                Some(""),
                Some("   "),
                Some("abcd"),
                Some(BAD_HEX_64),
                Some(PLUS_PREFIXED_KEY_64),
            ] {
                let mut map = valid_prod_map();
                match value {
                    Some(v) => {
                        map.insert(key, v);
                    }
                    None => {
                        map.remove(key);
                    }
                }
                assert!(from_map(&map).is_err(), "expected {key}={value:?} to fail");
            }
        }

        let mut same = valid_prod_map();
        same.insert("CHESS2GM_LOG_HMAC_KEY_HEX", VALID_KEY_A);
        let err = from_map(&same).err().unwrap();
        assert!(err.contains("distinct"), "{err}");

        let mut same_upper = valid_prod_map();
        same_upper.insert(
            "CHESS2GM_HANDOFF_KEY_HEX",
            "0102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F20",
        );
        same_upper.insert(
            "CHESS2GM_LOG_HMAC_KEY_HEX",
            " 0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20 ",
        );
        let err = from_map(&same_upper).err().unwrap();
        assert!(err.contains("distinct"), "{err}");
    }

    #[test]
    fn production_requires_valid_https_allowed_origins() {
        let mut map = valid_prod_map();
        map.remove("CHESS2GM_ALLOWED_ORIGINS");
        assert!(
            from_map(&map)
                .err()
                .unwrap()
                .contains("CHESS2GM_ALLOWED_ORIGINS")
        );

        for invalid in [
            "",
            " , , ",
            "*",
            "https://*",
            "https://*.torkiv.com",
            "http://chess2gm.torkiv.com",
            "https://chess2gm.torkiv.com/path",
            "https://chess2gm.torkiv.com/",
            "https://chess2gm.torkiv.com?a=1",
            "https://chess2gm.torkiv.com#frag",
            "https://chess2gm.torkiv.com:",
            "https://Chess2GM.torkiv.com",
            "https://chess2gm.torkiv.com:443",
        ] {
            let mut map = valid_prod_map();
            map.insert("CHESS2GM_ALLOWED_ORIGINS", invalid);
            assert!(
                from_map(&map).is_err(),
                "expected origin rejection for {invalid:?}"
            );
        }
    }

    #[test]
    fn production_requires_engine_path_webhook_secret_and_loopback_metrics_unless_opted_out() {
        let mut map = valid_prod_map();
        map.remove("CHESS2GM_ENGINE_PATH");
        assert!(
            from_map(&map)
                .err()
                .unwrap()
                .contains("CHESS2GM_ENGINE_PATH")
        );
        map.insert("CHESS2GM_ENGINE_PATH", "   ");
        assert!(
            from_map(&map)
                .err()
                .unwrap()
                .contains("CHESS2GM_ENGINE_PATH")
        );
        map.insert("CHESS2GM_ALLOW_DEGRADED_ENGINE", "1");
        assert!(
            from_map(&map)
                .expect("break-glass degraded engine")
                .allow_degraded_engine
        );

        let mut map = valid_prod_map();
        map.remove("POLAR_WEBHOOK_SECRET");
        assert!(
            from_map(&map)
                .err()
                .unwrap()
                .contains("POLAR_WEBHOOK_SECRET")
        );
        map.insert("POLAR_WEBHOOK_SECRET", "not-a-whsec");
        assert!(
            from_map(&map)
                .err()
                .unwrap()
                .contains("POLAR_WEBHOOK_SECRET")
        );
        map.remove("POLAR_WEBHOOK_SECRET");
        map.insert("CHESS2GM_BILLING_DISABLED", "1");
        assert!(from_map(&map).expect("billing disabled").billing_disabled);

        for bind in ["0.0.0.0:9101", "[::]:9101", "10.0.0.5:9101"] {
            let mut map = valid_prod_map();
            map.insert("CHESS2GM_METRICS_BIND", bind);
            assert!(
                from_map(&map)
                    .err()
                    .unwrap()
                    .contains("CHESS2GM_METRICS_BIND"),
                "expected rejection for metrics bind {bind}"
            );
            map.insert("CHESS2GM_METRICS_ALLOW_NONLOCAL", "1");
            assert!(
                from_map(&map).is_ok(),
                "expected opt-in nonlocal metrics bind {bind}"
            );
        }

        for flag in [
            "CHESS2GM_ALLOW_DEGRADED_ENGINE",
            "CHESS2GM_BILLING_DISABLED",
            "CHESS2GM_METRICS_ALLOW_NONLOCAL",
        ] {
            let mut map = valid_prod_map();
            map.insert(flag, "true");
            assert!(from_map(&map).err().unwrap().contains(flag));
        }
    }

    #[test]
    fn nonlocal_development_bind_still_rejects_unsafe_defaults() {
        let base = HashMap::from([
            ("CHESS2GM_BIND", "0.0.0.0:3001"),
            ("CHESS2GM_HANDOFF_KEY_HEX", VALID_KEY_A),
            ("CHESS2GM_LOG_HMAC_KEY_HEX", VALID_KEY_B),
        ]);
        assert!(from_map(&base).is_ok());

        let mut test_id = base.clone();
        test_id.insert("CHESS2GM_TEST_IDENTITY", "1");
        assert!(
            from_map(&test_id)
                .err()
                .unwrap()
                .contains("CHESS2GM_TEST_IDENTITY")
        );

        let mut cookie = base.clone();
        cookie.insert("CHESS2GM_DEV_INSECURE_COOKIE", "1");
        assert!(
            from_map(&cookie)
                .err()
                .unwrap()
                .contains("CHESS2GM_DEV_INSECURE_COOKIE")
        );

        let mut missing_handoff = base.clone();
        missing_handoff.remove("CHESS2GM_HANDOFF_KEY_HEX");
        assert!(
            from_map(&missing_handoff)
                .err()
                .unwrap()
                .contains("CHESS2GM_HANDOFF_KEY_HEX")
        );

        let mut missing_hmac = base;
        missing_hmac.remove("CHESS2GM_LOG_HMAC_KEY_HEX");
        assert!(
            from_map(&missing_hmac)
                .err()
                .unwrap()
                .contains("CHESS2GM_LOG_HMAC_KEY_HEX")
        );
    }

    #[test]
    fn production_rejects_pg_env_overrides_all_zero_keys_partial_google_and_trims_inputs() {
        for pg_var in ["PGHOST", "PGHOSTADDR", "PGSSLMODE"] {
            let mut map = valid_prod_map();
            map.insert(pg_var, "203.0.113.5");
            let err = from_map(&map)
                .err()
                .unwrap_or_else(|| panic!("expected {pg_var} rejection"));
            assert!(err.contains(pg_var), "{pg_var}: {err}");

            let cli_err = database_url_from_lookup(|name| Ok(map.get(name).map(|&v| v.to_owned())))
                .err()
                .unwrap_or_else(|| panic!("expected CLI {pg_var} rejection"));
            assert!(cli_err.contains(pg_var), "CLI {pg_var}: {cli_err}");
        }

        let zero_key = "0000000000000000000000000000000000000000000000000000000000000000";
        for key in ["CHESS2GM_HANDOFF_KEY_HEX", "CHESS2GM_LOG_HMAC_KEY_HEX"] {
            let mut map = valid_prod_map();
            map.insert(key, zero_key);
            let err = from_map(&map)
                .err()
                .unwrap_or_else(|| panic!("expected all-zero {key} rejection"));
            assert!(err.contains("all zeros"), "{key}: {err}");
        }

        for partial in [
            vec![("GOOGLE_CLIENT_ID", "cid")],
            vec![("GOOGLE_CLIENT_ID", "cid"), ("GOOGLE_CLIENT_SECRET", "sec")],
            vec![("GOOGLE_REDIRECT_URI", "https://chess2gm.torkiv.com/cb")],
        ] {
            let mut map = valid_prod_map();
            for (k, v) in partial {
                map.insert(k, v);
            }
            let err = from_map(&map).err().expect("partial GOOGLE_* must fail");
            assert!(err.contains("GOOGLE_CLIENT_ID"), "{err}");
        }

        let mut full_google = valid_prod_map();
        full_google.insert("GOOGLE_CLIENT_ID", "cid");
        full_google.insert("GOOGLE_CLIENT_SECRET", "sec");
        full_google.insert("GOOGLE_REDIRECT_URI", "https://chess2gm.torkiv.com/cb");
        assert!(from_map(&full_google).is_ok());

        let mut padded = valid_prod_map();
        padded.insert("CHESS2GM_BIND", " 0.0.0.0:3001 ");
        padded.insert("CHESS2GM_GUEST_TTL_DAYS", " 45 ");
        padded.insert(
            "DATABASE_URL",
            " postgresql://app:s3cr3t@db.example.com:5432/chess2gm?sslmode=verify-full ",
        );
        let cfg = from_map(&padded).expect("trimmed inputs should pass");
        assert_eq!(cfg.ttl_days, 45);
        assert_eq!(
            cfg.database_url.as_deref(),
            Some("postgresql://app:s3cr3t@db.example.com:5432/chess2gm?sslmode=verify-full")
        );
        let cli_url = database_url_from_lookup(|name| Ok(padded.get(name).map(|&v| v.to_owned())))
            .expect("CLI helper should trim valid production URL");
        assert_eq!(
            cli_url,
            "postgresql://app:s3cr3t@db.example.com:5432/chess2gm?sslmode=verify-full"
        );
    }
}
