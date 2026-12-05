use anyhow::Result;

pub struct Config {
    pub bind_addr: String,
    pub database_url: String,
    pub soroban_rpc_url: String,
    pub jwt_secret: String,
    pub api_keys: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();
        Ok(Self {
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://localhost:5432/zk_credit_bureau".into()),
            soroban_rpc_url: std::env::var("SOROBAN_RPC_URL")
                .unwrap_or_else(|_| "https://soroban-testnet.stellar.org".into()),
            jwt_secret: std::env::var("JWT_SECRET")
                .unwrap_or_else(|_| "dev-secret-change-in-production".into()),
            api_keys: std::env::var("API_KEYS").unwrap_or_default(),
        })
    }
}
