use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgConnection;

const CACHE_TTL: Duration = Duration::from_secs(2);
const MAX_CACHED_DATABASES: usize = 64;

#[derive(Clone)]
struct CachedSettings {
    value: SettingsVersion,
    expires_at: Instant,
}

static CURRENT_CACHE: LazyLock<Mutex<HashMap<i64, CachedSettings>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsVersion {
    pub settings_version_id: String,
    pub settings: Value,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailedSettingsVersion {
    pub settings_version_id: String,
    pub settings: Value,
    pub reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsSpec {
    pub provisional: bool,
    pub justification_full_at: f64,
    pub justification_partial_at: f64,
    pub import_max_games: u32,
    pub reliable_change: Option<f64>,
    #[serde(default)]
    pub reliable_change_criteria: Option<Value>,
    #[serde(default)]
    pub allocation: Option<Value>,
    #[serde(default)]
    pub practice_mix: Option<Value>,
    #[serde(default)]
    pub mining: Option<Value>,
    #[serde(default)]
    pub playout: Option<Value>,
    #[serde(default)]
    pub lesson_routing: Option<Value>,
    #[serde(default)]
    pub repertoire: Option<Value>,
    pub minimum_games: Option<u32>,
    pub minimum_items: Option<u32>,
    pub baseline_rule: Option<Value>,
    pub benchmark_length: Option<u32>,
    pub benchmark_cadence: Option<Value>,
    pub subscore_criteria: Option<Value>,
    pub game_analysis: Option<Value>,
    pub run_abandon_after_days: u32,
    pub challenge_move_limit: u32,
    pub activity_max_ms: u32,
    pub response_time_slack_ms: u32,
    pub immediate_rate_per_minute: u32,
    #[serde(default)]
    pub limits: LimitSettings,
    #[serde(default)]
    pub auth: AuthSettings,
    #[serde(default)]
    pub entitlements: EntitlementSettings,
    #[serde(default)]
    pub billing: BillingSettings,
    #[serde(default = "default_rate_min_sample")]
    pub rate_min_sample: u32,
    #[serde(default = "default_estimate_min_sample")]
    pub estimate_min_sample: u32,
    #[serde(default = "default_justification_estimate_min_sample")]
    pub justification_estimate_min_sample: u32,
    #[serde(default = "default_review_gaps")]
    pub review_gaps: Vec<u32>,
    #[serde(default = "default_benchmark_min_interval_days")]
    pub benchmark_min_interval_days: u32,
    #[serde(default = "default_benchmark_min_assessed_share")]
    pub benchmark_min_assessed_share: f64,
    #[serde(default = "default_benchmark_max_repeat_members")]
    pub benchmark_max_repeat_members: u32,
    #[serde(default = "default_benchmark_abandon_after_hours")]
    pub benchmark_abandon_after_hours: u32,
}

fn default_benchmark_min_interval_days() -> u32 {
    14
}

fn default_benchmark_min_assessed_share() -> f64 {
    0.75
}

fn default_benchmark_max_repeat_members() -> u32 {
    0
}

fn default_benchmark_abandon_after_hours() -> u32 {
    24
}

fn default_rate_min_sample() -> u32 {
    5
}

fn default_estimate_min_sample() -> u32 {
    10
}

fn default_justification_estimate_min_sample() -> u32 {
    10
}

fn default_review_gaps() -> Vec<u32> {
    vec![1, 3, 7, 14, 30]
}

impl Default for SettingsSpec {
    fn default() -> Self {
        Self {
            provisional: true,
            justification_full_at: 1.0,
            justification_partial_at: 0.5,
            import_max_games: 2000,
            reliable_change: None,
            reliable_change_criteria: None,
            allocation: None,
            practice_mix: None,
            mining: None,
            playout: None,
            lesson_routing: None,
            repertoire: None,
            minimum_games: None,
            minimum_items: None,
            baseline_rule: None,
            benchmark_length: None,
            benchmark_cadence: None,
            subscore_criteria: None,
            game_analysis: None,
            run_abandon_after_days: 14,
            challenge_move_limit: 32,
            activity_max_ms: 3_600_000,
            response_time_slack_ms: 5_000,
            immediate_rate_per_minute: 60,
            limits: LimitSettings::default(),
            auth: AuthSettings::default(),
            entitlements: EntitlementSettings::default(),
            billing: BillingSettings::default(),
            rate_min_sample: default_rate_min_sample(),
            estimate_min_sample: default_estimate_min_sample(),
            justification_estimate_min_sample: default_justification_estimate_min_sample(),
            review_gaps: default_review_gaps(),
            benchmark_min_interval_days: default_benchmark_min_interval_days(),
            benchmark_min_assessed_share: default_benchmark_min_assessed_share(),
            benchmark_max_repeat_members: default_benchmark_max_repeat_members(),
            benchmark_abandon_after_hours: default_benchmark_abandon_after_hours(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct LimitSettings {
    pub guest_create_per_minute: u32,
    pub sign_in_per_minute: u32,
    pub authenticated_writes_per_minute: u32,
    pub export_per_day: u32,
    pub webhook_per_minute: u32,
    pub engine_units_per_day: u64,
}

impl Default for LimitSettings {
    fn default() -> Self {
        Self {
            guest_create_per_minute: 30,
            sign_in_per_minute: 20,
            authenticated_writes_per_minute: 300,
            export_per_day: 5,
            webhook_per_minute: 1_200,
            engine_units_per_day: 100_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct AuthSettings {
    pub session_ttl_days: u32,
    pub challenge_ttl_minutes: u32,
    pub magic_link_ttl_minutes: u32,
    pub parked_cookie_days: u32,
    pub self_rekey_min_days: u32,
    pub throttle_window_seconds: u32,
    pub throttle_max_failures: u32,
}

impl Default for AuthSettings {
    fn default() -> Self {
        Self {
            session_ttl_days: 30,
            challenge_ttl_minutes: 15,
            magic_link_ttl_minutes: 15,
            parked_cookie_days: 7,
            self_rekey_min_days: 7,
            throttle_window_seconds: 900,
            throttle_max_failures: 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct EntitlementSettings {
    pub free_daily_audits: u32,
    pub free_daily_immediate: u32,
    pub free_daily_imports: u32,
    pub free_import_max_games: u32,
    pub free_game_analysis_per_month: u32,
    pub pro_daily_audits: u32,
    pub pro_daily_immediate: u32,
    pub pro_daily_imports: u32,
}

impl Default for EntitlementSettings {
    fn default() -> Self {
        Self {
            free_daily_audits: 50,
            free_daily_immediate: 200,
            free_daily_imports: 10,
            free_import_max_games: 50,
            free_game_analysis_per_month: 5,
            pro_daily_audits: 2_000,
            pro_daily_immediate: 5_000,
            pro_daily_imports: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct BillingSettings {
    pub past_due_grace_days: u32,
    pub checkout_session_ttl_minutes: u32,
}

impl Default for BillingSettings {
    fn default() -> Self {
        Self {
            past_due_grace_days: 5,
            checkout_session_ttl_minutes: 60,
        }
    }
}

impl LimitSettings {
    pub fn validate(&self) -> Result<(), SettingsError> {
        if !(1..=10_000).contains(&self.guest_create_per_minute) {
            return Err(SettingsError::Invalid(
                "limits.guestCreatePerMinute must be between 1 and 10000".into(),
            ));
        }
        if !(1..=10_000).contains(&self.sign_in_per_minute) {
            return Err(SettingsError::Invalid(
                "limits.signInPerMinute must be between 1 and 10000".into(),
            ));
        }
        if !(1..=50_000).contains(&self.authenticated_writes_per_minute) {
            return Err(SettingsError::Invalid(
                "limits.authenticatedWritesPerMinute must be between 1 and 50000".into(),
            ));
        }
        if !(1..=1_000).contains(&self.export_per_day) {
            return Err(SettingsError::Invalid(
                "limits.exportPerDay must be between 1 and 1000".into(),
            ));
        }
        if !(1..=100_000).contains(&self.webhook_per_minute) {
            return Err(SettingsError::Invalid(
                "limits.webhookPerMinute must be between 1 and 100000".into(),
            ));
        }
        if self.engine_units_per_day > 100_000_000 {
            return Err(SettingsError::Invalid(
                "limits.engineUnitsPerDay must be at most 100000000".into(),
            ));
        }
        Ok(())
    }
}

impl AuthSettings {
    pub fn validate(&self) -> Result<(), SettingsError> {
        if !(1..=90).contains(&self.session_ttl_days) {
            return Err(SettingsError::Invalid(
                "auth.sessionTtlDays must be between 1 and 90".into(),
            ));
        }
        if !(1..=60).contains(&self.challenge_ttl_minutes) {
            return Err(SettingsError::Invalid(
                "auth.challengeTtlMinutes must be between 1 and 60".into(),
            ));
        }
        if !(1..=60).contains(&self.magic_link_ttl_minutes) {
            return Err(SettingsError::Invalid(
                "auth.magicLinkTtlMinutes must be between 1 and 60".into(),
            ));
        }
        if !(1..=30).contains(&self.parked_cookie_days) {
            return Err(SettingsError::Invalid(
                "auth.parkedCookieDays must be between 1 and 30".into(),
            ));
        }
        if !(1..=365).contains(&self.self_rekey_min_days) {
            return Err(SettingsError::Invalid(
                "auth.selfRekeyMinDays must be between 1 and 365".into(),
            ));
        }
        if !(60..=86_400).contains(&self.throttle_window_seconds) {
            return Err(SettingsError::Invalid(
                "auth.throttleWindowSeconds must be between 60 and 86400".into(),
            ));
        }
        if !(1..=100).contains(&self.throttle_max_failures) {
            return Err(SettingsError::Invalid(
                "auth.throttleMaxFailures must be between 1 and 100".into(),
            ));
        }
        Ok(())
    }
}

impl EntitlementSettings {
    pub fn validate(&self) -> Result<(), SettingsError> {
        if !(1..=10_000).contains(&self.free_daily_audits)
            || !(1..=100_000).contains(&self.free_daily_immediate)
            || !(1..=1_000).contains(&self.free_daily_imports)
            || !(1..=10_000).contains(&self.free_import_max_games)
            || !(1..=1_000).contains(&self.free_game_analysis_per_month)
            || !(1..=100_000).contains(&self.pro_daily_audits)
            || !(1..=500_000).contains(&self.pro_daily_immediate)
            || !(1..=10_000).contains(&self.pro_daily_imports)
        {
            return Err(SettingsError::Invalid(
                "entitlements limits are out of allowed bounds".into(),
            ));
        }
        Ok(())
    }
}

impl BillingSettings {
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.past_due_grace_days > 30 {
            return Err(SettingsError::Invalid(
                "billing.pastDueGraceDays must be between 0 and 30".into(),
            ));
        }
        if !(5..=1_440).contains(&self.checkout_session_ttl_minutes) {
            return Err(SettingsError::Invalid(
                "billing.checkoutSessionTtlMinutes must be between 5 and 1440".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum SettingsError {
    Invalid(String),
    Database(sqlx::Error),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => f.write_str(msg),
            Self::Database(err) => write!(f, "database error: {err}"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl From<sqlx::Error> for SettingsError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingChange {
    pub key: String,
    pub before: Option<Value>,
    pub after: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    Inserted { settings_version_id: String },
    Unchanged { settings_version_id: String },
}

impl ApplyOutcome {
    pub fn settings_version_id(&self) -> &str {
        match self {
            Self::Inserted {
                settings_version_id,
            }
            | Self::Unchanged {
                settings_version_id,
            } => settings_version_id,
        }
    }
}

impl SettingsSpec {
    pub fn parse_json_str(raw: &str) -> Result<Self, SettingsError> {
        let spec: Self = serde_json::from_str(raw)
            .map_err(|error| SettingsError::Invalid(format!("invalid settings JSON: {error}")))?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), SettingsError> {
        if !self.justification_full_at.is_finite()
            || !self.justification_partial_at.is_finite()
            || self.justification_partial_at <= 0.0
            || self.justification_partial_at > self.justification_full_at
            || self.justification_full_at > 1.0
        {
            return Err(SettingsError::Invalid(
                "justificationPartialAt must be in (0, justificationFullAt] and justificationFullAt <= 1.0".into(),
            ));
        }
        if !(1..=100_000).contains(&self.import_max_games) {
            return Err(SettingsError::Invalid(
                "importMaxGames must be between 1 and 100000".into(),
            ));
        }
        if !(1..=3650).contains(&self.run_abandon_after_days) {
            return Err(SettingsError::Invalid(
                "runAbandonAfterDays must be between 1 and 3650".into(),
            ));
        }
        if !(1..=256).contains(&self.challenge_move_limit) {
            return Err(SettingsError::Invalid(
                "challengeMoveLimit must be between 1 and 256".into(),
            ));
        }
        if !(1_000..=86_400_000).contains(&self.activity_max_ms) {
            return Err(SettingsError::Invalid(
                "activityMaxMs must be between 1000 and 86400000".into(),
            ));
        }
        if self.response_time_slack_ms > 300_000 {
            return Err(SettingsError::Invalid(
                "responseTimeSlackMs must be between 0 and 300000".into(),
            ));
        }
        if !(1..=1_000).contains(&self.immediate_rate_per_minute) {
            return Err(SettingsError::Invalid(
                "immediateRatePerMinute must be between 1 and 1000".into(),
            ));
        }
        if let Some(rc) = self.reliable_change
            && (!rc.is_finite() || rc <= 0.0)
        {
            return Err(SettingsError::Invalid(
                "reliableChange must be positive when set".into(),
            ));
        }
        if let Some(ref criteria_val) = self.reliable_change_criteria
            && crate::progress::reliable::ReliableChangeCriteria::from_settings_value(Some(
                criteria_val,
            ))
            .is_err()
        {
            return Err(SettingsError::Invalid(
                "reliableChangeCriteria is invalid".into(),
            ));
        }
        if crate::allocation::engine::AllocationSettings::from_settings_value(
            self.allocation.as_ref(),
        )
        .is_err()
        {
            return Err(SettingsError::Invalid(
                "allocation settings are invalid".into(),
            ));
        }
        if crate::practice_mix::MixSettings::from_settings_value(self.practice_mix.as_ref())
            .is_err()
        {
            return Err(SettingsError::Invalid(
                "practiceMix settings are invalid".into(),
            ));
        }
        if crate::mining::MiningConfig::from_settings_value(self.mining.as_ref()).is_err() {
            return Err(SettingsError::Invalid("mining settings are invalid".into()));
        }
        if crate::playout::PlayOutConfig::from_settings_value(self.playout.as_ref()).is_err() {
            return Err(SettingsError::Invalid(
                "playout settings are invalid".into(),
            ));
        }
        if crate::lessons::LessonRoutingConfig::from_settings_value(self.lesson_routing.as_ref())
            .is_err()
        {
            return Err(SettingsError::Invalid(
                "lessonRouting settings are invalid".into(),
            ));
        }
        if crate::repertoire::RepertoireConfig::from_settings_value(self.repertoire.as_ref())
            .is_err()
        {
            return Err(SettingsError::Invalid(
                "repertoire settings are invalid".into(),
            ));
        }
        if let Some(min_games) = self.minimum_games
            && !(1..=100_000).contains(&min_games)
        {
            return Err(SettingsError::Invalid(
                "minimumGames must be between 1 and 100000".into(),
            ));
        }
        if let Some(min_items) = self.minimum_items
            && !(1..=100_000).contains(&min_items)
        {
            return Err(SettingsError::Invalid(
                "minimumItems must be between 1 and 100000".into(),
            ));
        }
        if let Some(length) = self.benchmark_length
            && !(1..=500).contains(&length)
        {
            return Err(SettingsError::Invalid(
                "benchmarkLength must be between 1 and 500".into(),
            ));
        }
        GameAnalysisConfig::from_settings_value(self.game_analysis.as_ref())?;
        if self.baseline_rule.is_some() {
            BaselineRuleConfig::from_settings_value(
                self.baseline_rule.as_ref(),
                self.import_max_games,
            )?;
        }
        self.limits.validate()?;
        self.auth.validate()?;
        self.entitlements.validate()?;
        self.billing.validate()?;
        if self.benchmark_min_interval_days > 365
            || !self.benchmark_min_assessed_share.is_finite()
            || !(0.0 < self.benchmark_min_assessed_share
                && self.benchmark_min_assessed_share <= 1.0)
            || self.benchmark_max_repeat_members > 100
            || !(1..=720).contains(&self.benchmark_abandon_after_hours)
        {
            return Err(SettingsError::Invalid(
                "benchmark settings are out of allowed bounds".into(),
            ));
        }
        if !(1..=1000).contains(&self.rate_min_sample)
            || !(1..=10_000).contains(&self.estimate_min_sample)
            || !(1..=10_000).contains(&self.justification_estimate_min_sample)
            || self.review_gaps.is_empty()
            || self.review_gaps.len() > 20
            || self.review_gaps.iter().any(|&g| !(1..=3650).contains(&g))
        {
            return Err(SettingsError::Invalid(
                "progression sample minimums and reviewGaps must be within valid bounds".into(),
            ));
        }
        Ok(())
    }

    pub fn to_value(&self) -> Result<Value, SettingsError> {
        serde_json::to_value(self).map_err(|error| {
            SettingsError::Invalid(format!("failed to serialize settings: {error}"))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct GameAnalysisConfig {
    pub depth: u32,
    pub plies_per_player_per_day: u32,
    pub plies_global_per_day: u32,
    pub exact_max_loss_cp: i32,
    pub inaccuracy_max_loss_cp: i32,
    pub mistake_max_loss_cp: i32,
    pub winning_threshold_cp: i32,
    pub low_clock_seconds: f64,
}

impl Default for GameAnalysisConfig {
    fn default() -> Self {
        Self {
            depth: 10,
            plies_per_player_per_day: 500,
            plies_global_per_day: 10_000,
            exact_max_loss_cp: 15,
            inaccuracy_max_loss_cp: 50,
            mistake_max_loss_cp: 150,
            winning_threshold_cp: 200,
            low_clock_seconds: 30.0,
        }
    }
}

impl GameAnalysisConfig {
    pub fn from_settings_value(val: Option<&Value>) -> Result<Self, SettingsError> {
        let cfg = match val {
            None | Some(Value::Null) => Self::default(),
            Some(v) => serde_json::from_value::<Self>(v.clone()).map_err(|e| {
                SettingsError::Invalid(format!("invalid gameAnalysis setting: {e}"))
            })?,
        };
        if !(1..=30).contains(&cfg.depth)
            || cfg.plies_per_player_per_day == 0
            || cfg.plies_global_per_day < cfg.plies_per_player_per_day
            || cfg.exact_max_loss_cp < 0
            || cfg.inaccuracy_max_loss_cp < cfg.exact_max_loss_cp
            || cfg.mistake_max_loss_cp < cfg.inaccuracy_max_loss_cp
            || cfg.winning_threshold_cp <= 0
            || !cfg.low_clock_seconds.is_finite()
            || cfg.low_clock_seconds < 0.0
        {
            return Err(SettingsError::Invalid(
                "gameAnalysis fields are out of valid bounds".into(),
            ));
        }
        Ok(cfg)
    }

    pub fn config_version(&self, manifest_sha256: &str) -> String {
        use sha2::{Digest, Sha256};
        let canonical = serde_json::json!({
            "manifestSha256": manifest_sha256,
            "depth": self.depth,
            "exactMaxLossCp": self.exact_max_loss_cp,
            "inaccuracyMaxLossCp": self.inaccuracy_max_loss_cp,
            "mistakeMaxLossCp": self.mistake_max_loss_cp,
            "winningThresholdCp": self.winning_threshold_cp,
            "lowClockSeconds": self.low_clock_seconds,
        });
        let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
        let mut h = Sha256::new();
        h.update(b"chess2gm.game-analysis.v1\n");
        h.update(bytes);
        format!("{:x}", h.finalize())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(default)]
pub struct BaselineRuleConfig {
    pub rule_version: String,
    pub recent_games: u32,
    pub window_days: u32,
    pub min_games: u32,
}

impl Default for BaselineRuleConfig {
    fn default() -> Self {
        Self {
            rule_version: "baseline-v1".to_owned(),
            recent_games: 20,
            window_days: 90,
            min_games: 10,
        }
    }
}

impl BaselineRuleConfig {
    pub fn from_settings_value(
        val: Option<&Value>,
        import_max_games: u32,
    ) -> Result<Self, SettingsError> {
        let cfg = match val {
            None | Some(Value::Null) => Self {
                recent_games: 20.min(import_max_games),
                min_games: 10.min(import_max_games),
                ..Self::default()
            },
            Some(v) => serde_json::from_value::<Self>(v.clone()).map_err(|e| {
                SettingsError::Invalid(format!("invalid baselineRule setting: {e}"))
            })?,
        };
        if cfg.rule_version.trim().is_empty()
            || cfg.recent_games == 0
            || cfg.recent_games > import_max_games
            || cfg.window_days == 0
            || cfg.window_days > 3650
            || cfg.min_games == 0
            || cfg.min_games > cfg.recent_games
        {
            return Err(SettingsError::Invalid(
                "baselineRule recentGames must be between 1 and importMaxGames with valid minGames/windowDays".into(),
            ));
        }
        Ok(cfg)
    }
}

pub fn validate_reason(reason: &str) -> Result<String, SettingsError> {
    let trimmed = reason.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 512 || trimmed.chars().any(char::is_control)
    {
        return Err(SettingsError::Invalid(
            "reason must be 1..=512 non-control characters".into(),
        ));
    }
    Ok(trimmed.to_owned())
}

pub fn diff(current: &Value, proposed: &SettingsSpec) -> Result<Vec<SettingChange>, SettingsError> {
    let target_value = proposed.to_value()?;
    let target_map = target_value
        .as_object()
        .ok_or_else(|| SettingsError::Invalid("settings must be a JSON object".into()))?;

    let current_parsed = serde_json::from_value::<SettingsSpec>(current.clone())
        .ok()
        .and_then(|spec| serde_json::to_value(spec).ok());
    let current_obj = current_parsed
        .as_ref()
        .unwrap_or(current)
        .as_object()
        .cloned()
        .unwrap_or_default();

    let mut all_keys: BTreeMap<&str, Option<&Value>> = BTreeMap::new();
    for (k, v) in target_map {
        all_keys.insert(k.as_str(), Some(v));
    }
    for k in current_obj.keys() {
        all_keys.entry(k.as_str()).or_insert(None);
    }

    let mut changes = Vec::new();
    for (key, after_opt) in all_keys {
        let before = current_obj.get(key).cloned();
        let after = after_opt.cloned().unwrap_or(Value::Null);
        if before.as_ref() != Some(&after) {
            changes.push(SettingChange {
                key: key.to_owned(),
                before,
                after,
            });
        }
    }
    Ok(changes)
}

async fn db_context(connection: &mut PgConnection) -> Result<(i64, bool), sqlx::Error> {
    sqlx::query_as(
        "SELECT
           (SELECT oid::bigint FROM pg_catalog.pg_database WHERE datname = pg_catalog.current_database()),
           pg_catalog.pg_current_xact_id_if_assigned() IS NOT NULL",
    )
    .fetch_one(connection)
    .await
}

async fn fetch_current_uncached(
    connection: &mut PgConnection,
) -> Result<SettingsVersion, sqlx::Error> {
    sqlx::query_as(
        "SELECT settings_version_id::text, settings
         FROM c2gm.settings_versions
         ORDER BY created_at DESC, settings_version_id DESC
         LIMIT 1",
    )
    .fetch_one(connection)
    .await
}

pub async fn current(connection: &mut PgConnection) -> Result<SettingsVersion, sqlx::Error> {
    let (db_oid, in_write_tx) = db_context(connection).await?;
    let now = Instant::now();
    if !in_write_tx {
        let guard = CURRENT_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = guard.get(&db_oid)
            && entry.expires_at > now
        {
            return Ok(entry.value.clone());
        }
    }

    let latest = fetch_current_uncached(connection).await?;
    if !in_write_tx {
        let mut guard = CURRENT_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_CACHED_DATABASES {
            guard.retain(|_, v| v.expires_at > now);
            if guard.len() >= MAX_CACHED_DATABASES {
                guard.clear();
            }
        }
        guard.insert(
            db_oid,
            CachedSettings {
                value: latest.clone(),
                expires_at: Instant::now() + CACHE_TTL,
            },
        );
    }
    Ok(latest)
}

pub async fn current_spec(pool: &sqlx::PgPool) -> Result<SettingsSpec, SettingsError> {
    let mut conn = pool.acquire().await?;
    current_spec_conn(&mut conn).await
}

pub async fn current_spec_conn(conn: &mut PgConnection) -> Result<SettingsSpec, SettingsError> {
    let row = current(conn).await?;
    serde_json::from_value(row.settings)
        .map_err(|error| SettingsError::Invalid(format!("invalid stored settings: {error}")))
}

pub async fn show(connection: &mut PgConnection) -> Result<DetailedSettingsVersion, sqlx::Error> {
    sqlx::query_as(
        "SELECT settings_version_id::text,
                settings,
                reason,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at
         FROM c2gm.settings_versions
         ORDER BY created_at DESC, settings_version_id DESC
         LIMIT 1",
    )
    .fetch_one(connection)
    .await
}

pub async fn apply(
    connection: &mut PgConnection,
    spec: &SettingsSpec,
    reason: &str,
) -> Result<ApplyOutcome, SettingsError> {
    spec.validate()?;
    let reason = validate_reason(reason)?;
    let (db_oid, _) = db_context(connection).await?;

    sqlx::query(
        "SELECT pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('c2gm.settings_versions'))",
    )
    .execute(&mut *connection)
    .await?;

    let existing = fetch_current_uncached(connection).await?;
    if let Ok(existing_spec) = serde_json::from_value::<SettingsSpec>(existing.settings.clone())
        && &existing_spec == spec
    {
        return Ok(ApplyOutcome::Unchanged {
            settings_version_id: existing.settings_version_id,
        });
    }

    let new_id = generate_version_id()?;
    let value = spec.to_value()?;
    let inserted_id: String = sqlx::query_scalar(
        "INSERT INTO c2gm.settings_versions(settings_version_id, settings, reason, created_at)
         VALUES(
           $1,
           $2,
           $3,
           GREATEST(
             clock_timestamp(),
             (SELECT COALESCE(max(created_at), '-infinity'::timestamptz) + interval '1 microsecond'
              FROM c2gm.settings_versions)
           )
         )
         RETURNING settings_version_id::text",
    )
    .bind(&new_id)
    .bind(value)
    .bind(&reason)
    .fetch_one(&mut *connection)
    .await?;

    CURRENT_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&db_oid);

    Ok(ApplyOutcome::Inserted {
        settings_version_id: inserted_id,
    })
}

pub fn format_changes(changes: &[SettingChange]) -> String {
    if changes.is_empty() {
        return "unchanged".into();
    }
    let mut out = String::new();
    for change in changes {
        let before = change
            .before
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_else(|| "<unset>".into());
        out.push_str(&format!("{}: {} -> {}\n", change.key, before, change.after));
    }
    out
}

fn generate_version_id() -> Result<String, SettingsError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| SettingsError::Invalid(format!("failed to generate id: {error}")))?;
    let mut id = String::with_capacity(35);
    id.push_str("sv-");
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut id, "{byte:02x}");
    }
    Ok(id)
}

pub fn serialize_spec_map(spec: &SettingsSpec) -> Result<Map<String, Value>, SettingsError> {
    let Value::Object(map) = spec.to_value()? else {
        return Err(SettingsError::Invalid(
            "settings must be a JSON object".into(),
        ));
    };
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_in_current_settings_file_is_valid() {
        let raw = include_str!("../../../content/settings/current.json");
        let spec = SettingsSpec::parse_json_str(raw).expect("content/settings/current.json valid");
        assert_eq!(spec.activity_max_ms, 3_600_000);
        assert_eq!(spec.response_time_slack_ms, 5_000);
        assert_eq!(spec.immediate_rate_per_minute, 60);
    }

    #[test]
    fn refuses_unknown_keys_and_out_of_range_values() {
        let base = include_str!("../../../content/settings/current.json");
        let mut obj: Value = serde_json::from_str(base).unwrap();
        obj["unexpectedKey"] = Value::Bool(true);
        assert!(SettingsSpec::parse_json_str(&obj.to_string()).is_err());

        for (key, bad) in [
            ("justificationPartialAt", serde_json::json!(0.0)),
            ("justificationPartialAt", serde_json::json!(1.2)),
            ("justificationFullAt", serde_json::json!(0.4)),
            ("importMaxGames", serde_json::json!(0)),
            ("runAbandonAfterDays", serde_json::json!(0)),
            ("challengeMoveLimit", serde_json::json!(257)),
            ("activityMaxMs", serde_json::json!(999)),
            ("activityMaxMs", serde_json::json!(86_400_001)),
            ("responseTimeSlackMs", serde_json::json!(300_001)),
            ("immediateRatePerMinute", serde_json::json!(0)),
            ("immediateRatePerMinute", serde_json::json!(1001)),
        ] {
            let mut mutated: Value = serde_json::from_str(base).unwrap();
            mutated[key] = bad;
            assert!(
                SettingsSpec::parse_json_str(&mutated.to_string()).is_err(),
                "{key} out of range should fail"
            );
        }
    }

    #[test]
    fn diff_detects_no_change_and_exact_changes() {
        let raw = include_str!("../../../content/settings/current.json");
        let mut parsed_json: Value = serde_json::from_str(raw).unwrap();
        // Integer 1 vs 1.0 should still match SettingsSpec equality cleanly.
        parsed_json["justificationFullAt"] = serde_json::json!(1);
        let spec = SettingsSpec::parse_json_str(raw).unwrap();
        assert!(diff(&parsed_json, &spec).unwrap().is_empty());

        let mut next = spec.clone();
        next.activity_max_ms = 1_800_000;
        let changes = diff(&parsed_json, &next).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].key, "activityMaxMs");
        assert_eq!(changes[0].after, serde_json::json!(1_800_000));
    }
}
