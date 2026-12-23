pub mod evaluator;
pub mod planner;
pub mod stage;
pub mod supervisor;

fn retryable(error: &sqlx::Error) -> bool {
    matches!(
        error
            .as_database_error()
            .and_then(|db| db.code())
            .as_deref(),
        Some("40P01" | "40001")
    )
}

fn dependency_failure(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::PoolTimedOut
        | sqlx::Error::PoolClosed
        | sqlx::Error::Io(_)
        | sqlx::Error::Tls(_) => true,
        _ => error
            .as_database_error()
            .and_then(|db| db.code())
            .is_some_and(|code| {
                code.starts_with("08") || code.starts_with("57P") || code == "53300"
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::dependency_failure;

    #[test]
    fn connection_and_pool_failures_are_dependency_failures() {
        assert!(dependency_failure(&sqlx::Error::PoolTimedOut));
        assert!(dependency_failure(&sqlx::Error::PoolClosed));
        assert!(dependency_failure(&sqlx::Error::Io(
            std::io::ErrorKind::ConnectionReset.into()
        )));
        assert!(!dependency_failure(&sqlx::Error::RowNotFound));
    }
}
