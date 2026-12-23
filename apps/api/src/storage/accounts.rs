use crate::{
    identity::{IdentityProvider, VerifiedIdentity, random_hex, sha256_hex},
    storage::StorageError,
};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Row};
use std::fmt;

const SESSION_PREFIX: &str = "c2gm.sess.v1.";
const PARKED_PREFIX: &str = "c2gm.parked.v1.";
const HANDOFF_PREFIX: &str = "c2gm.hoff.v1.";

const DEFAULT_HANDOFF_PROOF_SECS: i32 = 900;
const MIN_COMMIT_RETRY_WINDOW_SECS: i32 = 120;

#[derive(Clone)]
pub struct HandoffCipher {
    key: std::sync::Arc<LessSafeKey>,
}

impl fmt::Debug for HandoffCipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandoffCipher").finish_non_exhaustive()
    }
}

impl Default for HandoffCipher {
    fn default() -> Self {
        Self::ephemeral()
    }
}

impl HandoffCipher {
    pub fn from_key_bytes(key_bytes: [u8; 32]) -> Result<Self, &'static str> {
        let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes).map_err(|_| "INVALID_AEAD_KEY")?;
        Ok(Self {
            key: std::sync::Arc::new(LessSafeKey::new(unbound)),
        })
    }

    pub fn from_hex_str(raw: &str) -> Result<Self, &'static str> {
        let bytes = crate::config::decode_hex_key_32(raw)?;
        Self::from_key_bytes(bytes)
    }

    pub fn ephemeral() -> Self {
        let mut key_bytes = [0u8; 32];
        getrandom::fill(&mut key_bytes).expect("system entropy for ephemeral handoff cipher");
        Self::from_key_bytes(key_bytes).expect("valid 256-bit key")
    }

    pub fn seal(
        &self,
        aad_context: &str,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, Vec<u8>), StorageError> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        getrandom::fill(&mut nonce_bytes)
            .map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?;
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let mut buf = plaintext.to_vec();
        self.key
            .seal_in_place_append_tag(nonce, Aad::from(aad_context.as_bytes()), &mut buf)
            .map_err(|_| StorageError::Invalid("HANDOFF_SEAL_FAILED"))?;
        Ok((nonce_bytes.to_vec(), buf))
    }

    pub fn open(
        &self,
        aad_context: &str,
        nonce_bytes: &[u8],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, StorageError> {
        let nonce_arr: [u8; NONCE_LEN] = nonce_bytes
            .try_into()
            .map_err(|_| StorageError::Invalid("HANDOFF_DECRYPT_FAILED"))?;
        let nonce = Nonce::assume_unique_for_key(nonce_arr);
        let mut buf = ciphertext.to_vec();
        let plain_len = self
            .key
            .open_in_place(nonce, Aad::from(aad_context.as_bytes()), &mut buf)
            .map_err(|_| StorageError::Invalid("HANDOFF_DECRYPT_FAILED"))?
            .len();
        buf.truncate(plain_len);
        Ok(buf)
    }
}

#[derive(Clone, Debug)]
pub struct SessionAuthInfo {
    pub session_sha256: String,
    pub account_id: String,
    pub primary_principal_id: Option<String>,
    pub expires_at: String,
}

#[derive(Clone, Debug)]
pub struct ParkedGuestInfo {
    pub credential_sha256: String,
    pub principal_id: String,
    pub expires_at: String,
    pub expired: bool,
}

#[derive(Clone)]
pub struct IssuedSession {
    pub session_id_sha256: String,
    pub secret: String,
    pub account_id: String,
    pub primary_principal_id: Option<String>,
    pub expires_at: String,
    pub max_age_seconds: i64,
}

impl fmt::Debug for IssuedSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IssuedSession")
            .field("account_id", &self.account_id)
            .field("primary_principal_id", &self.primary_principal_id)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimOutcome {
    pub action: &'static str,
    pub principal_id: String,
    pub read_only_unresolved_runs: i32,
    pub replayed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedHandoff {
    pub handoff_id: String,
    pub kind: String,
    pub proof: String,
    pub expires_at: String,
    pub retry_expires_at: String,
    pub committed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffCommitResult {
    pub handoff_id: String,
    pub kind: String,
    pub principal_id: String,
    pub replacement_secret: String,
    pub expires_at: String,
    pub max_age_seconds: i64,
    pub retry_expires_at: String,
    pub replayed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SealedReplayPayload {
    principal_id: String,
    replacement_secret: String,
    expires_at: String,
    max_age_seconds: i64,
}

pub fn is_session_secret(secret: &str) -> bool {
    secret.len() == SESSION_PREFIX.len() + 64 && secret.starts_with(SESSION_PREFIX)
}

pub fn is_parked_secret(secret: &str) -> bool {
    secret.len() == PARKED_PREFIX.len() + 64 && secret.starts_with(PARKED_PREFIX)
}

pub fn is_handoff_proof(proof: &str) -> bool {
    proof.len() == HANDOFF_PREFIX.len() + 64 && proof.starts_with(HANDOFF_PREFIX)
}

pub async fn authenticate_session(
    pool: &PgPool,
    secret: &str,
) -> Result<Option<SessionAuthInfo>, StorageError> {
    if !is_session_secret(secret) {
        return Ok(None);
    }
    let session_sha = sha256_hex(secret);
    let row = sqlx::query(
        "WITH updated AS (
           UPDATE c2gm.sessions s
           SET last_seen_at = clock_timestamp()
           FROM c2gm.accounts a
           WHERE s.session_sha256 = $1
             AND s.account_id = a.account_id
             AND a.erased_at IS NULL
             AND s.revoked_at IS NULL
             AND s.expires_at > clock_timestamp()
           RETURNING s.session_sha256, s.account_id, s.expires_at
         )
         SELECT u.session_sha256::text,
                u.account_id::text,
                to_char(u.expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                (
                  SELECT ap.principal_id::text
                  FROM c2gm.account_principals ap
                  JOIN c2gm.principals p USING(principal_id)
                  WHERE ap.account_id = u.account_id
                    AND ap.role = 'PRIMARY'
                    AND p.erased_at IS NULL
                    AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
                ) AS primary_principal_id
         FROM updated u",
    )
    .bind(&session_sha)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| SessionAuthInfo {
        session_sha256: r.get("session_sha256"),
        account_id: r.get("account_id"),
        primary_principal_id: r.get("primary_principal_id"),
        expires_at: r.get("expires_at"),
    }))
}

pub async fn authenticate_parked(
    pool: &PgPool,
    secret: &str,
    extend_days: u32,
) -> Result<Option<ParkedGuestInfo>, StorageError> {
    if !is_parked_secret(secret) {
        return Ok(None);
    }
    let cred_sha = sha256_hex(secret);
    let row = sqlx::query(
        "SELECT c.credential_sha256::text,
                c.principal_id::text,
                c.revoked_at IS NOT NULL AS revoked,
                c.expires_at <= clock_timestamp() AS expired,
                to_char(c.expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                p.erased_at IS NOT NULL
                  OR EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id) AS erased,
                EXISTS(SELECT FROM c2gm.account_principals ap WHERE ap.principal_id = p.principal_id) AS linked
         FROM c2gm.credentials c
         JOIN c2gm.principals p USING(principal_id)
         WHERE c.credential_sha256 = $1
           AND c.scope = 'PARKED'",
    )
    .bind(&cred_sha)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };
    let revoked: bool = r.get("revoked");
    let erased: bool = r.get("erased");
    let linked: bool = r.get("linked");
    if revoked || erased || linked {
        return Ok(None);
    }
    let expired: bool = r.get("expired");
    let principal_id: String = r.get("principal_id");
    if expired {
        return Ok(Some(ParkedGuestInfo {
            credential_sha256: cred_sha,
            principal_id,
            expires_at: r.get("expires_at"),
            expired: true,
        }));
    }

    let days = i32::try_from(extend_days.clamp(1, 30)).unwrap_or(7);
    let new_expires_at: String = sqlx::query_scalar(
        "UPDATE c2gm.credentials
         SET expires_at = clock_timestamp() + make_interval(days => $2)
         WHERE credential_sha256 = $1
           AND scope = 'PARKED'
           AND revoked_at IS NULL
           AND expires_at > clock_timestamp()
         RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(&cred_sha)
    .bind(days)
    .fetch_one(pool)
    .await?;

    Ok(Some(ParkedGuestInfo {
        credential_sha256: cred_sha,
        principal_id,
        expires_at: new_expires_at,
        expired: false,
    }))
}

pub async fn authenticate_credential_principal(
    pool: &PgPool,
    secret: &str,
    allowed_scope: &str,
) -> Result<Option<(String, String)>, StorageError> {
    let valid_shape = match allowed_scope {
        "GUEST" => secret.len() == 78 && secret.starts_with("c2gm.guest.v1."),
        "PARKED" => is_parked_secret(secret),
        _ => false,
    };
    if !valid_shape {
        return Ok(None);
    }
    let hash = sha256_hex(secret);
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT c.credential_sha256::text, c.principal_id::text
         FROM c2gm.credentials c
         JOIN c2gm.principals p USING(principal_id)
         WHERE c.credential_sha256 = $1
           AND c.scope = $2
           AND c.revoked_at IS NULL
           AND c.expires_at > clock_timestamp()
           AND p.erased_at IS NULL
           AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp() OR p.retention_hold_at IS NOT NULL)
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)",
    )
    .bind(&hash)
    .bind(allowed_scope)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn upsert_account_and_create_session(
    pool: &PgPool,
    identity: &VerifiedIdentity,
    session_ttl_days: u32,
) -> Result<IssuedSession, StorageError> {
    if !identity.email_verified && matches!(identity.provider, IdentityProvider::GoogleOidc) {
        return Err(StorageError::Invalid("UNVERIFIED_EMAIL"));
    }
    let ttl_days = i32::try_from(session_ttl_days.clamp(1, 90)).unwrap_or(30);
    let secret = format!(
        "{SESSION_PREFIX}{}",
        random_hex(32).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let session_sha = sha256_hex(&secret);
    let subject_sha = sha256_hex(&format!(
        "{}:{}",
        identity.provider.as_str(),
        identity.subject
    ));
    let candidate_account_id = format!(
        "acct-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );

    let mut tx = pool.begin().await?;
    // Serialize account creation/lookup per (provider, subject) to prevent race duplicates.
    sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext($1))")
        .bind(&subject_sha)
        .execute(&mut *tx)
        .await?;

    let existing: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT s.account_id::text,
                to_char(a.erased_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM c2gm.auth_subjects s
         JOIN c2gm.accounts a USING(account_id)
         WHERE s.provider = $1 AND s.subject = $2
         FOR UPDATE OF a",
    )
    .bind(identity.provider.as_str())
    .bind(&identity.subject)
    .fetch_optional(&mut *tx)
    .await?;

    let account_id = match existing {
        Some((_acct, Some(_erased))) => {
            // Step 1 erased before maintenance job deleted auth_subjects: refuse resurrection cleanly.
            return Err(StorageError::Forbidden);
        }
        Some((acct, None)) => acct,
        None => {
            sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES ($1)")
                .bind(&candidate_account_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO c2gm.auth_subjects(
                   provider, subject, subject_sha256, email_normalized, email_verified, account_id
                 ) VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(identity.provider.as_str())
            .bind(&identity.subject)
            .bind(&subject_sha)
            .bind(identity.email_normalized.as_deref())
            .bind(identity.email_verified)
            .bind(&candidate_account_id)
            .execute(&mut *tx)
            .await?;
            candidate_account_id
        }
    };

    let expires_at: String = sqlx::query_scalar(
        "INSERT INTO c2gm.sessions(session_sha256, account_id, expires_at)
         VALUES ($1, $2, clock_timestamp() + make_interval(days => $3))
         RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(&session_sha)
    .bind(&account_id)
    .bind(ttl_days)
    .fetch_one(&mut *tx)
    .await?;

    let primary_principal_id: Option<String> = sqlx::query_scalar(
        "SELECT ap.principal_id::text
         FROM c2gm.account_principals ap
         JOIN c2gm.principals p USING(principal_id)
         WHERE ap.account_id = $1 AND ap.role = 'PRIMARY' AND p.erased_at IS NULL",
    )
    .bind(&account_id)
    .fetch_optional(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(IssuedSession {
        session_id_sha256: session_sha,
        secret,
        account_id,
        primary_principal_id,
        expires_at,
        max_age_seconds: i64::from(ttl_days) * 86_400,
    })
}

pub async fn ensure_primary_principal(
    pool: &PgPool,
    account_id: &str,
) -> Result<String, StorageError> {
    let mut tx = pool.begin().await?;
    let active_acct: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL FOR UPDATE",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;
    if active_acct.is_none() {
        return Err(StorageError::NotFound);
    }

    if let Some((existing, active)) = sqlx::query_as::<_, (String, bool)>(
        "SELECT ap.principal_id::text,
                (p.erased_at IS NULL
                 AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)) AS active
         FROM c2gm.account_principals ap
         JOIN c2gm.principals p USING(principal_id)
         WHERE ap.account_id = $1 AND ap.role = 'PRIMARY'",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?
    {
        if !active {
            return Err(StorageError::NotFound);
        }
        tx.commit().await?;
        return Ok(existing);
    }

    let principal_id = format!(
        "acct-p-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    sqlx::query("INSERT INTO c2gm.principals(principal_id, kind) VALUES ($1, 'ACCOUNT')")
        .bind(&principal_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO c2gm.account_principals(account_id, principal_id, role)
         VALUES ($1, $2, 'PRIMARY')",
    )
    .bind(account_id)
    .bind(&principal_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(principal_id)
}

pub async fn revoke_session(pool: &PgPool, session_sha: &str) -> Result<(), StorageError> {
    sqlx::query(
        "UPDATE c2gm.sessions
         SET revoked_at = clock_timestamp()
         WHERE session_sha256 = $1 AND revoked_at IS NULL",
    )
    .bind(session_sha)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn revoke_all_sessions(pool: &PgPool, account_id: &str) -> Result<u64, StorageError> {
    let result = sqlx::query(
        "UPDATE c2gm.sessions
         SET revoked_at = clock_timestamp()
         WHERE account_id = $1 AND revoked_at IS NULL",
    )
    .bind(account_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn linked_principals(
    connection: &mut PgConnection,
    account_id: &str,
) -> Result<Vec<(String, String)>, StorageError> {
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT ap.principal_id::text, ap.role
         FROM c2gm.account_principals ap
         JOIN c2gm.principals p USING(principal_id)
         WHERE ap.account_id = $1
           AND p.erased_at IS NULL
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
         ORDER BY (ap.role <> 'PRIMARY'), ap.claimed_at, ap.principal_id",
    )
    .bind(account_id)
    .fetch_all(connection)
    .await?;
    Ok(rows)
}

pub async fn promote_or_claim_guest(
    pool: &PgPool,
    account_id: &str,
    guest_or_parked_secret: &str,
) -> Result<ClaimOutcome, StorageError> {
    let scope_allowed = if guest_or_parked_secret.len() == 78
        && guest_or_parked_secret.starts_with("c2gm.guest.v1.")
    {
        "GUEST"
    } else if is_parked_secret(guest_or_parked_secret) {
        "PARKED"
    } else {
        return Err(StorageError::Invalid("INVALID_GUEST_CREDENTIAL"));
    };
    let cred_sha = sha256_hex(guest_or_parked_secret);

    let mut tx = pool.begin().await?;
    let active_account: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL FOR UPDATE",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;
    if active_account.is_none() {
        return Err(StorageError::NotFound);
    }

    let cred_row = sqlx::query(
        "SELECT c.principal_id::text,
                c.revoked_at IS NOT NULL AS revoked,
                c.expires_at <= clock_timestamp() AS expired,
                p.retention_hold_at IS NOT NULL AS held,
                p.erased_at IS NOT NULL
                  OR EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id) AS erased
         FROM c2gm.credentials c
         JOIN c2gm.principals p USING(principal_id)
         WHERE c.credential_sha256 = $1
           AND c.scope = $2
         FOR UPDATE OF p",
    )
    .bind(&cred_sha)
    .bind(scope_allowed)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(cred) = cred_row else {
        return Err(StorageError::Invalid("INVALID_GUEST_CREDENTIAL"));
    };
    let guest_principal: String = cred.get("principal_id");
    let erased: bool = cred.get("erased");
    if erased {
        return Err(StorageError::NotFound);
    }

    let existing_link: Option<(String, String)> = sqlx::query_as(
        "SELECT account_id::text, role
         FROM c2gm.account_principals
         WHERE principal_id = $1
         FOR UPDATE",
    )
    .bind(&guest_principal)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((linked_account, linked_role)) = existing_link {
        if linked_account != account_id {
            // Competing claim by another account: refuse without leaking account details.
            return Err(StorageError::AlreadyClaimed);
        }
        let unresolved: i64 = sqlx::query_scalar(
            "SELECT count(*)
             FROM c2gm.runs r
             WHERE r.principal_id = $1
               AND NOT EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id)",
        )
        .bind(&guest_principal)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(ClaimOutcome {
            action: if linked_role == "PRIMARY" {
                "PROMOTED"
            } else {
                "CLAIMED"
            },
            principal_id: guest_principal,
            read_only_unresolved_runs: if linked_role == "PRIMARY" {
                0
            } else {
                i32::try_from(unresolved).unwrap_or(i32::MAX)
            },
            replayed: true,
        });
    }

    let revoked: bool = cred.get("revoked");
    let expired: bool = cred.get("expired");
    let held: bool = cred.get("held");
    // Unclaimed credential must not be revoked and must either be live or under a retention hold for a live parked credential.
    // Note: if expired && !held -> expired guest cannot be claimed; if expired && held && scope=="PARKED" -> T-037-09 says an expired parked cookie is refused, whereas a valid parked cookie after guest expiry is live!
    if revoked || expired {
        return Err(StorageError::Invalid("EXPIRED_OR_REVOKED_GUEST_CREDENTIAL"));
    }

    let has_primary: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.account_principals
           WHERE account_id = $1 AND role = 'PRIMARY'
         )",
    )
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;

    let _ = held;
    if !has_primary {
        sqlx::query("SELECT c2gm.promote_guest($1, $2)")
            .bind(&guest_principal)
            .bind(account_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(ClaimOutcome {
            action: "PROMOTED",
            principal_id: guest_principal,
            read_only_unresolved_runs: 0,
            replayed: false,
        })
    } else {
        let unresolved: i32 = sqlx::query_scalar("SELECT c2gm.claim_guest($1, $2)")
            .bind(&guest_principal)
            .bind(account_id)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(ClaimOutcome {
            action: "CLAIMED",
            principal_id: guest_principal,
            read_only_unresolved_runs: unresolved,
            replayed: false,
        })
    }
}

pub async fn prepare_handoff(
    pool: &PgPool,
    cipher: &HandoffCipher,
    kind: &str,
    session_sha: &str,
    account_id: &str,
    source_secret: &str,
) -> Result<PreparedHandoff, StorageError> {
    let required_scope = match kind {
        "SET_ASIDE" => "GUEST",
        "SIGN_OUT_RESTORE" => "PARKED",
        _ => return Err(StorageError::Invalid("INVALID_HANDOFF_KIND")),
    };
    let Some((cred_sha, guest_principal)) =
        authenticate_credential_principal(pool, source_secret, required_scope).await?
    else {
        return Err(StorageError::Invalid("INVALID_SOURCE_CREDENTIAL"));
    };

    let mut tx = pool.begin().await?;
    // Global lock order: principals -> sessions -> credentials -> guest_handoffs (matches commit_handoff).
    let guest_active: Option<i32> = sqlx::query_scalar(
        "SELECT 1
         FROM c2gm.principals p
         WHERE p.principal_id = $1
           AND p.erased_at IS NULL
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
           AND NOT EXISTS(SELECT FROM c2gm.account_principals ap WHERE ap.principal_id = p.principal_id)
         FOR UPDATE OF p",
    )
    .bind(&guest_principal)
    .fetch_optional(&mut *tx)
    .await?;
    if guest_active.is_none() {
        return Err(StorageError::Conflict);
    }

    let session_ok: Option<i32> = sqlx::query_scalar(
        "SELECT 1
         FROM c2gm.sessions s
         JOIN c2gm.accounts a USING(account_id)
         WHERE s.session_sha256 = $1
           AND s.account_id = $2
           AND s.revoked_at IS NULL
           AND s.expires_at > clock_timestamp()
           AND a.erased_at IS NULL
         FOR UPDATE OF s",
    )
    .bind(session_sha)
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;
    if session_ok.is_none() {
        return Err(StorageError::NotFound);
    }

    if let Some(row) = sqlx::query(
        "SELECT handoff_id::text,
                state,
                sealed_prepared_proof,
                prepared_nonce,
                retry_expires_at <= clock_timestamp() + make_interval(secs => $3) AS insufficient_window,
                to_char(retry_expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS retry_expires_at
         FROM c2gm.guest_handoffs
         WHERE kind = $1 AND source_credential_sha256 = $2
         FOR UPDATE",
    )
    .bind(kind)
    .bind(&cred_sha)
    .bind(MIN_COMMIT_RETRY_WINDOW_SECS)
    .fetch_optional(&mut *tx)
    .await?
    {
        let handoff_id: String = row.get("handoff_id");
        let state: String = row.get("state");
        let insufficient_window: bool = row.get("insufficient_window");
        let sealed_proof: Vec<u8> = row.get("sealed_prepared_proof");
        let nonce: Vec<u8> = row.get("prepared_nonce");
        let retry_expires_at: String = row.get("retry_expires_at");

        if state == "PREPARED" && insufficient_window {
            let new_proof = format!(
                "{HANDOFF_PREFIX}{}",
                random_hex(32).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let new_proof_sha = sha256_hex(&new_proof);
            let aad = format!("c2gm.prepared.v1|{kind}|{handoff_id}|{guest_principal}");
            let (new_nonce, new_sealed) = cipher.seal(&aad, new_proof.as_bytes())?;
            let refreshed_expiry: String = sqlx::query_scalar(
                "UPDATE c2gm.guest_handoffs
                 SET initiating_session_sha256 = $2,
                     proof_sha256 = $3,
                     sealed_prepared_proof = $4,
                     prepared_nonce = $5,
                     retry_expires_at = clock_timestamp() + make_interval(secs => $6)
                 WHERE handoff_id = $1
                 RETURNING to_char(retry_expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
            )
            .bind(&handoff_id)
            .bind(session_sha)
            .bind(&new_proof_sha)
            .bind(&new_sealed)
            .bind(&new_nonce)
            .bind(DEFAULT_HANDOFF_PROOF_SECS)
            .fetch_one(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(PreparedHandoff {
                handoff_id,
                kind: kind.to_owned(),
                proof: new_proof,
                expires_at: refreshed_expiry.clone(),
                retry_expires_at: refreshed_expiry,
                committed: false,
            });
        }

        let aad = format!("c2gm.prepared.v1|{kind}|{handoff_id}|{guest_principal}");
        let plain_proof = cipher.open(&aad, &nonce, &sealed_proof)?;
        let proof = String::from_utf8(plain_proof)
            .map_err(|_| StorageError::Invalid("HANDOFF_DECRYPT_FAILED"))?;
        tx.commit().await?;
        return Ok(PreparedHandoff {
            handoff_id,
            kind: kind.to_owned(),
            proof,
            expires_at: retry_expires_at.clone(),
            retry_expires_at,
            committed: state == "COMMITTED",
        });
    }

    let handoff_id = format!(
        "hoff-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let proof = format!(
        "{HANDOFF_PREFIX}{}",
        random_hex(32).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let proof_sha = sha256_hex(&proof);
    let aad = format!("c2gm.prepared.v1|{kind}|{handoff_id}|{guest_principal}");
    let (nonce, sealed_proof) = cipher.seal(&aad, proof.as_bytes())?;

    let expires_at: String = sqlx::query_scalar(
        "INSERT INTO c2gm.guest_handoffs(
           handoff_id, kind, principal_id, initiating_session_sha256,
           source_credential_sha256, proof_sha256, state,
           sealed_prepared_proof, prepared_nonce, retry_expires_at
         ) VALUES ($1, $2, $3, $4, $5, $6, 'PREPARED', $7, $8, clock_timestamp() + make_interval(secs => $9))
         RETURNING to_char(retry_expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(&handoff_id)
    .bind(kind)
    .bind(&guest_principal)
    .bind(session_sha)
    .bind(&cred_sha)
    .bind(&proof_sha)
    .bind(&sealed_proof)
    .bind(&nonce)
    .bind(DEFAULT_HANDOFF_PROOF_SECS)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(PreparedHandoff {
        handoff_id,
        kind: kind.to_owned(),
        proof,
        expires_at: expires_at.clone(),
        retry_expires_at: expires_at,
        committed: false,
    })
}

pub async fn commit_handoff(
    pool: &PgPool,
    cipher: &HandoffCipher,
    kind: &str,
    proof: &str,
    active_session: Option<&SessionAuthInfo>,
    source_secret: Option<&str>,
    replacement_ttl_days: i32,
) -> Result<HandoffCommitResult, StorageError> {
    if !is_handoff_proof(proof) {
        return Err(StorageError::Invalid("INVALID_HANDOFF_PROOF"));
    }
    let proof_sha = sha256_hex(proof);
    let mut tx = pool.begin().await?;

    let preview = sqlx::query(
        "SELECT h.handoff_id::text,
                h.kind,
                h.principal_id::text,
                h.initiating_session_sha256,
                h.source_credential_sha256,
                h.state,
                h.sealed_replay,
                h.replay_nonce,
                h.retry_expires_at <= clock_timestamp() AS retry_expired,
                h.retry_expires_at < clock_timestamp() + make_interval(secs => $3) AS window_too_short,
                to_char(h.retry_expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS retry_expires_at
         FROM c2gm.guest_handoffs h
         WHERE h.proof_sha256 = $1 AND h.kind = $2",
    )
    .bind(&proof_sha)
    .bind(kind)
    .bind(MIN_COMMIT_RETRY_WINDOW_SECS)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(pre) = preview else {
        return Err(StorageError::Invalid("INVALID_HANDOFF_PROOF"));
    };
    let handoff_id: String = pre.get("handoff_id");
    let principal_id: String = pre.get("principal_id");
    let preview_init_sess: String = pre.get("initiating_session_sha256");

    // Lock in strict global order: principals -> sessions -> credentials -> guest_handoffs
    // (matches prepare_handoff and avoids deadlocks with concurrent handoff/claim/erasure).
    let princ_ok: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.principals
         WHERE principal_id = $1
           AND erased_at IS NULL
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = $1)
         FOR UPDATE",
    )
    .bind(&principal_id)
    .fetch_optional(&mut *tx)
    .await?;
    if princ_ok.is_none() {
        return Err(StorageError::NotFound);
    }

    if kind == "SIGN_OUT_RESTORE" {
        sqlx::query(
            "SELECT session_sha256 FROM c2gm.sessions WHERE session_sha256 = $1 FOR UPDATE",
        )
        .bind(&preview_init_sess)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "SELECT credential_sha256 FROM c2gm.credentials WHERE principal_id = $1 FOR UPDATE",
    )
    .bind(&principal_id)
    .execute(&mut *tx)
    .await?;

    let h = sqlx::query(
        "SELECT state,
                initiating_session_sha256,
                source_credential_sha256,
                sealed_replay,
                replay_nonce,
                retry_expires_at <= clock_timestamp() AS retry_expired,
                retry_expires_at < clock_timestamp() + make_interval(secs => $2) AS window_too_short,
                to_char(retry_expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS retry_expires_at
         FROM c2gm.guest_handoffs
         WHERE handoff_id = $1
         FOR UPDATE",
    )
    .bind(&handoff_id)
    .bind(MIN_COMMIT_RETRY_WINDOW_SECS)
    .fetch_one(&mut *tx)
    .await?;

    let state: String = h.get("state");
    let init_sess_sha: String = h.get("initiating_session_sha256");
    let source_cred_sha: String = h.get("source_credential_sha256");
    let retry_expired: bool = h.get("retry_expired");
    let retry_expires_at: String = h.get("retry_expires_at");

    if state == "COMMITTED" {
        if retry_expired {
            return Err(StorageError::Gone("HANDOFF_EXPIRED"));
        }
        if kind == "SET_ASIDE" {
            // T-037-09: SET_ASIDE retry requires the same still-active initiating session.
            let Some(sess) = active_session else {
                return Err(StorageError::Forbidden);
            };
            if sess.session_sha256 != init_sess_sha {
                return Err(StorageError::Forbidden);
            }
        }
        let sealed_opt: Option<Vec<u8>> = h.get("sealed_replay");
        let nonce_opt: Option<Vec<u8>> = h.get("replay_nonce");
        let (Some(sealed), Some(nonce)) = (sealed_opt, nonce_opt) else {
            return Err(StorageError::Conflict);
        };
        let aad = format!("c2gm.handoff.v1|{kind}|{handoff_id}|{principal_id}");
        let plain = cipher.open(&aad, &nonce, &sealed)?;
        let decoded: SealedReplayPayload = serde_json::from_slice(&plain)
            .map_err(|_| StorageError::Invalid("HANDOFF_DECRYPT_FAILED"))?;
        tx.commit().await?;
        return Ok(HandoffCommitResult {
            handoff_id,
            kind: kind.to_owned(),
            principal_id: decoded.principal_id,
            replacement_secret: decoded.replacement_secret,
            expires_at: decoded.expires_at,
            max_age_seconds: decoded.max_age_seconds,
            retry_expires_at,
            replayed: true,
        });
    }

    // First commit path (`PREPARED`):
    let Some(sess) = active_session else {
        return Err(StorageError::Forbidden);
    };
    if sess.session_sha256 != init_sess_sha {
        return Err(StorageError::Forbidden);
    }
    let window_too_short: bool = h.get("window_too_short");
    if retry_expired || window_too_short {
        return Err(StorageError::Conflict);
    }

    let Some(raw_src) = source_secret else {
        return Err(StorageError::Invalid("MISSING_SOURCE_CREDENTIAL"));
    };
    if sha256_hex(raw_src) != source_cred_sha {
        return Err(StorageError::Invalid("INVALID_SOURCE_CREDENTIAL"));
    }

    let linked_anywhere: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM c2gm.account_principals WHERE principal_id = $1)",
    )
    .bind(&principal_id)
    .fetch_one(&mut *tx)
    .await?;
    if linked_anywhere {
        return Err(StorageError::Conflict);
    }

    let expected_src_scope = if kind == "SET_ASIDE" {
        "GUEST"
    } else {
        "PARKED"
    };
    let source_ok: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.credentials
         WHERE credential_sha256 = $1
           AND scope = $2
           AND revoked_at IS NULL
           AND expires_at > clock_timestamp()",
    )
    .bind(&source_cred_sha)
    .bind(expected_src_scope)
    .fetch_optional(&mut *tx)
    .await?;
    if source_ok.is_none() {
        return Err(StorageError::Invalid(
            "EXPIRED_OR_REVOKED_SOURCE_CREDENTIAL",
        ));
    }

    sqlx::query(
        "UPDATE c2gm.credentials SET revoked_at = clock_timestamp() WHERE credential_sha256 = $1",
    )
    .bind(&source_cred_sha)
    .execute(&mut *tx)
    .await?;

    let (replacement_scope, replacement_secret, days) = if kind == "SET_ASIDE" {
        sqlx::query(
            "UPDATE c2gm.principals
             SET retention_hold_at = COALESCE(retention_hold_at, clock_timestamp())
             WHERE principal_id = $1",
        )
        .bind(&principal_id)
        .execute(&mut *tx)
        .await?;
        let s = format!(
            "{PARKED_PREFIX}{}",
            random_hex(32).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        ("PARKED", s, replacement_ttl_days.clamp(1, 30))
    } else {
        // SIGN_OUT_RESTORE revokes initiating session, keeps retention_hold_at intact,
        // and refreshes principals.expires_at so training/submission triggers accept the restored guest.
        let guest_days = replacement_ttl_days.clamp(1, 90);
        sqlx::query(
            "UPDATE c2gm.sessions SET revoked_at = clock_timestamp()
             WHERE session_sha256 = $1 AND revoked_at IS NULL",
        )
        .bind(&init_sess_sha)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE c2gm.principals
             SET expires_at = GREATEST(COALESCE(expires_at, clock_timestamp()), clock_timestamp() + make_interval(days => $2))
             WHERE principal_id = $1",
        )
        .bind(&principal_id)
        .bind(guest_days)
        .execute(&mut *tx)
        .await?;
        let s = format!(
            "c2gm.guest.v1.{}",
            random_hex(32).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        ("GUEST", s, guest_days)
    };

    let replacement_sha = sha256_hex(&replacement_secret);
    let expires_at: String = sqlx::query_scalar(
        "INSERT INTO c2gm.credentials(credential_sha256, principal_id, scope, expires_at)
         VALUES ($1, $2, $3, clock_timestamp() + make_interval(days => $4))
         RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(&replacement_sha)
    .bind(&principal_id)
    .bind(replacement_scope)
    .bind(days)
    .fetch_one(&mut *tx)
    .await?;

    let max_age_seconds = i64::from(days) * 86_400;
    let payload = SealedReplayPayload {
        principal_id: principal_id.clone(),
        replacement_secret: replacement_secret.clone(),
        expires_at: expires_at.clone(),
        max_age_seconds,
    };
    let payload_bytes =
        serde_json::to_vec(&payload).map_err(|_| StorageError::Invalid("HANDOFF_SEAL_FAILED"))?;
    let aad = format!("c2gm.handoff.v1|{kind}|{handoff_id}|{principal_id}");
    let (nonce, sealed_replay) = cipher.seal(&aad, &payload_bytes)?;

    sqlx::query(
        "UPDATE c2gm.guest_handoffs
         SET state = 'COMMITTED',
             replacement_credential_sha256 = $2,
             sealed_replay = $3,
             replay_nonce = $4
         WHERE handoff_id = $1",
    )
    .bind(&handoff_id)
    .bind(&replacement_sha)
    .bind(&sealed_replay)
    .bind(&nonce)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    if kind == "SET_ASIDE" {
        let _ = ensure_primary_principal(pool, &sess.account_id).await?;
    }

    Ok(HandoffCommitResult {
        handoff_id,
        kind: kind.to_owned(),
        principal_id,
        replacement_secret,
        expires_at,
        max_age_seconds,
        retry_expires_at,
        replayed: false,
    })
}

pub async fn handoff_status(
    pool: &PgPool,
    proof: &str,
    active_session: Option<&SessionAuthInfo>,
) -> Result<Option<(String, String, bool, bool)>, StorageError> {
    if !is_handoff_proof(proof) {
        return Ok(None);
    }
    let proof_sha = sha256_hex(proof);
    let row = sqlx::query(
        "SELECT handoff_id::text, kind, state, initiating_session_sha256,
                sealed_replay IS NOT NULL AS has_replay,
                retry_expires_at <= clock_timestamp() AS expired
         FROM c2gm.guest_handoffs
         WHERE proof_sha256 = $1",
    )
    .bind(&proof_sha)
    .fetch_optional(pool)
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    let kind: String = r.get("kind");
    let state: String = r.get("state");
    let init_sess: String = r.get("initiating_session_sha256");
    let expired: bool = r.get("expired");
    if expired {
        return Ok(None);
    }
    if kind == "SET_ASIDE"
        && active_session.map(|s| s.session_sha256.as_str()) != Some(init_sess.as_str())
    {
        return Ok(None);
    }
    let has_replay: bool = r.get("has_replay");
    Ok(Some((
        r.get("handoff_id"),
        kind,
        state == "COMMITTED",
        has_replay,
    )))
}

pub async fn ack_handoff(
    pool: &PgPool,
    proof: &str,
    kind: &str,
    active_session: Option<&SessionAuthInfo>,
) -> Result<bool, StorageError> {
    if !is_handoff_proof(proof) {
        return Err(StorageError::Invalid("INVALID_HANDOFF_PROOF"));
    }
    let proof_sha = sha256_hex(proof);
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "SELECT handoff_id::text, initiating_session_sha256
         FROM c2gm.guest_handoffs
         WHERE proof_sha256 = $1 AND kind = $2
         FOR UPDATE",
    )
    .bind(&proof_sha)
    .bind(kind)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(r) = row else {
        return Ok(false);
    };
    let handoff_id: String = r.get("handoff_id");
    let init_sess: String = r.get("initiating_session_sha256");
    if kind == "SET_ASIDE"
        && active_session.map(|s| s.session_sha256.as_str()) != Some(init_sess.as_str())
    {
        return Err(StorageError::Forbidden);
    }
    sqlx::query(
        "UPDATE c2gm.guest_handoffs
         SET sealed_replay = NULL, replay_nonce = NULL
         WHERE handoff_id = $1",
    )
    .bind(&handoff_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_cipher_from_hex_str_requires_exact_ascii_hex() {
        assert!(HandoffCipher::from_hex_str("abcd").is_err());
        assert!(HandoffCipher::from_hex_str(&"z".repeat(64)).is_err());
        assert!(
            HandoffCipher::from_hex_str(
                "+102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20"
            )
            .is_err()
        );
        assert!(
            HandoffCipher::from_hex_str(
                "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20"
            )
            .is_ok()
        );
    }
}
