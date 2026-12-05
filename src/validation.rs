use crate::config::Config;

pub fn validate_config(config: &Config) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    if config.jwt_secret == "dev-secret-change-in-production"
        || config.jwt_secret == "change-me-in-production"
    {
        if !is_dev_environment() {
            errors.push("JWT_SECRET must be changed from default in production".to_string());
        }
    }

    if config.jwt_secret.len() < 32 {
        errors.push("JWT_SECRET should be at least 32 characters".to_string());
    }

    if config.jwt_expiry_secs == 0 {
        errors.push("JWT_EXPIRY_SECS must be greater than 0".to_string());
    }

    if config.jwt_expiry_secs > 86400 * 7 {
        errors.push("JWT_EXPIRY_SECS should not exceed 7 days".to_string());
    }

    if config.rate_limit_max_tokens == 0 {
        errors.push("RATE_LIMIT_MAX_TOKENS must be greater than 0".to_string());
    }

    if config.rate_limit_refill_rate == 0 {
        errors.push("RATE_LIMIT_REFILL_RATE must be greater than 0".to_string());
    }

    if config.rate_limit_interval_secs == 0 {
        errors.push("RATE_LIMIT_INTERVAL_SECS must be greater than 0".to_string());
    }

    if config.max_request_body_bytes == 0 {
        errors.push("MAX_REQUEST_BODY_BYTES must be greater than 0".to_string());
    }

    if config.max_request_body_bytes > 50 * 1024 * 1024 {
        errors.push("MAX_REQUEST_BODY_BYTES should not exceed 50MB".to_string());
    }

    if !config.database_url.starts_with("postgres://")
        && !config.database_url.starts_with("postgresql://")
    {
        errors.push("DATABASE_URL must be a valid PostgreSQL connection string".to_string());
    }

    if !config.soroban_rpc_url.starts_with("http://")
        && !config.soroban_rpc_url.starts_with("https://")
    {
        errors.push("SOROBAN_RPC_URL must be a valid HTTP(S) URL".to_string());
    }

    if config.bind_addr.is_empty() {
        errors.push("BIND_ADDR must not be empty".to_string());
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn is_dev_environment() -> bool {
    std::env::var("ENVIRONMENT")
        .unwrap_or_else(|_| "development".to_string())
        .to_lowercase()
        == "development"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config {
            bind_addr: "0.0.0.0:8080".to_string(),
            database_url: "postgres://localhost/test".to_string(),
            soroban_rpc_url: "https://soroban-testnet.stellar.org".to_string(),
            jwt_secret: "a-sufficiently-long-secret-for-tests-1234567890".to_string(),
            jwt_expiry_secs: 3600,
            api_keys: "".to_string(),
            cors_allowed_origins: "http://localhost:3000".to_string(),
            rate_limit_max_tokens: 100,
            rate_limit_refill_rate: 10,
            rate_limit_interval_secs: 1,
            max_request_body_bytes: 2 * 1024 * 1024,
            log_level: "info".to_string(),
        }
    }

    #[test]
    fn valid_config_passes() {
        assert!(validate_config(&test_config()).is_ok());
    }

    #[test]
    fn short_jwt_secret_fails() {
        let mut cfg = test_config();
        cfg.jwt_secret = "short".to_string();
        assert!(validate_config(&cfg).is_err());
    }

    #[test]
    fn zero_rate_limit_fails() {
        let mut cfg = test_config();
        cfg.rate_limit_max_tokens = 0;
        assert!(validate_config(&cfg).is_err());
    }

    #[test]
    fn invalid_database_url_fails() {
        let mut cfg = test_config();
        cfg.database_url = "mysql://localhost/test".to_string();
        assert!(validate_config(&cfg).is_err());
    }
}
