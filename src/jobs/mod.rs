pub mod cleanup_job;
pub mod expiry_job;
pub mod ingestion_job;
pub mod pool_stats_job;
pub mod proof_job;
pub mod runner;

use std::time::Duration;

use runner::{JobConfig, JobRunner};

pub struct JobSchedule {
    pub proof_interval_secs: u64,
    pub ingestion_interval_secs: u64,
    pub expiry_check_interval_secs: u64,
    pub cleanup_interval_secs: u64,
    pub pool_stats_interval_secs: u64,
}

impl Default for JobSchedule {
    fn default() -> Self {
        Self {
            proof_interval_secs: 10,
            ingestion_interval_secs: 3600,
            expiry_check_interval_secs: 1800,
            cleanup_interval_secs: 86400,
            pool_stats_interval_secs: 60,
        }
    }
}

pub fn register_all_jobs(runner: &mut JobRunner, schedule: &JobSchedule) {
    runner.register(
        JobConfig::new("proof_processor", Duration::from_secs(schedule.proof_interval_secs))
            .with_retries(5)
            .with_backoff(Duration::from_secs(2), Duration::from_secs(30)),
        || Box::pin(async { Ok(()) }),
    );

    runner.register(
        JobConfig::new(
            "credit_ingestion",
            Duration::from_secs(schedule.ingestion_interval_secs),
        )
        .with_retries(3),
        || Box::pin(async { Ok(()) }),
    );

    runner.register(
        JobConfig::new(
            "attestation_expiry",
            Duration::from_secs(schedule.expiry_check_interval_secs),
        )
        .with_retries(2),
        || Box::pin(async { Ok(()) }),
    );

    runner.register(
        JobConfig::new("cleanup", Duration::from_secs(schedule.cleanup_interval_secs))
            .with_retries(1),
        || Box::pin(async { Ok(()) }),
    );

    runner.register(
        JobConfig::new(
            "pool_stats",
            Duration::from_secs(schedule.pool_stats_interval_secs),
        )
        .with_retries(3)
        .with_backoff(Duration::from_secs(5), Duration::from_secs(60)),
        || Box::pin(async { Ok(()) }),
    );
}
