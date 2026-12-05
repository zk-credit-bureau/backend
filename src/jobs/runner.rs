use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::watch;

pub type BoxFuture = Pin<Box<dyn Future<Output = Result<(), JobError>> + Send>>;

#[derive(Debug)]
pub struct JobError {
    pub message: String,
    pub retryable: bool,
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl From<String> for JobError {
    fn from(message: String) -> Self {
        Self {
            message,
            retryable: false,
        }
    }
}

pub struct JobConfig {
    pub name: String,
    pub interval: Duration,
    pub max_retries: u32,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl JobConfig {
    pub fn new(name: &str, interval: Duration) -> Self {
        Self {
            name: name.to_string(),
            interval,
            max_retries: 3,
            initial_backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(60),
        }
    }

    pub fn with_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    pub fn with_backoff(mut self, initial: Duration, max: Duration) -> Self {
        self.initial_backoff = initial;
        self.max_backoff = max;
        self
    }
}

pub struct JobRunner {
    jobs: Vec<(JobConfig, Box<dyn Fn() -> BoxFuture + Send + Sync>)>,
    shutdown_tx: watch::Sender<bool>,
    shutdown_rx: watch::Receiver<bool>,
}

impl JobRunner {
    pub fn new() -> Self {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        Self {
            jobs: Vec::new(),
            shutdown_tx,
            shutdown_rx,
        }
    }

    pub fn register<F>(&mut self, config: JobConfig, job_fn: F)
    where
        F: Fn() -> BoxFuture + Send + Sync + 'static,
    {
        self.jobs.push((config, Box::new(job_fn)));
    }

    pub fn run(self) -> watch::Sender<bool> {
        let shutdown_tx = self.shutdown_tx;

        for (config, job_fn) in self.jobs {
            let mut shutdown_rx = self.shutdown_rx.clone();
            tokio::spawn(async move {
                tracing::info!(job = %config.name, "Starting background job");
                let mut interval = tokio::time::interval(config.interval);

                loop {
                    tokio::select! {
                        _ = interval.tick() => {
                            run_with_retry(&config, &job_fn).await;
                        }
                        _ = shutdown_rx.changed() => {
                            if *shutdown_rx.borrow() {
                                tracing::info!(job = %config.name, "Shutting down background job");
                                break;
                            }
                        }
                    }
                }
            });
        }

        shutdown_tx
    }
}

async fn run_with_retry(
    config: &JobConfig,
    job_fn: &(dyn Fn() -> BoxFuture + Send + Sync),
) {
    let mut attempts = 0;
    let mut backoff = config.initial_backoff;

    loop {
        match job_fn().await {
            Ok(()) => {
                tracing::debug!(job = %config.name, "Job completed successfully");
                return;
            }
            Err(e) => {
                attempts += 1;
                tracing::warn!(
                    job = %config.name,
                    attempt = attempts,
                    error = %e,
                    "Job execution failed"
                );

                if !e.retryable || attempts >= config.max_retries {
                    tracing::error!(
                        job = %config.name,
                        attempts = attempts,
                        "Job exhausted retries or not retryable"
                    );
                    return;
                }

                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(config.max_backoff);
            }
        }
    }
}
