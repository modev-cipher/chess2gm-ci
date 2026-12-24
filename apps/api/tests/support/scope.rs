use sqlx::PgPool;

pub async fn link_principals_for_test(pool: &PgPool, a: &str, b: &str) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let existing_a: Option<String> = sqlx::query_scalar(
        "SELECT account_id::text FROM c2gm.account_principals WHERE principal_id = $1 FOR UPDATE",
    )
    .bind(a)
    .fetch_optional(&mut *tx)
    .await?;

    let account_id = if let Some(id) = existing_a {
        id
    } else {
        let id = format!("scope-acct-{}", a.chars().take(48).collect::<String>());
        sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO c2gm.account_principals(account_id, principal_id, role)
             VALUES ($1, $2, 'PRIMARY')
             ON CONFLICT DO NOTHING",
        )
        .bind(&id)
        .bind(a)
        .execute(&mut *tx)
        .await?;
        id
    };

    sqlx::query(
        "INSERT INTO c2gm.account_principals(account_id, principal_id, role)
         VALUES ($1, $2, 'CLAIMED')
         ON CONFLICT (principal_id) DO NOTHING",
    )
    .bind(&account_id)
    .bind(b)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}
