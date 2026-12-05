use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, Response, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    future::Future,
    net::SocketAddr,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Instant,
};
use tower::{Layer, Service};

#[derive(Clone)]
pub struct RateLimitConfig {
    pub max_tokens: u32,
    pub refill_rate: u32,
    pub refill_interval_secs: u64,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            max_tokens: 100,
            refill_rate: 10,
            refill_interval_secs: 1,
        }
    }
}

struct TokenBucket {
    tokens: u32,
    max_tokens: u32,
    refill_rate: u32,
    refill_interval_secs: u64,
    last_refill: Instant,
}

impl TokenBucket {
    fn new(config: &RateLimitConfig) -> Self {
        Self {
            tokens: config.max_tokens,
            max_tokens: config.max_tokens,
            refill_rate: config.refill_rate,
            refill_interval_secs: config.refill_interval_secs,
            last_refill: Instant::now(),
        }
    }

    fn try_consume(&mut self) -> bool {
        self.refill();
        if self.tokens > 0 {
            self.tokens -= 1;
            true
        } else {
            false
        }
    }

    fn refill(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs();
        let intervals = elapsed / self.refill_interval_secs;
        if intervals > 0 {
            let new_tokens = intervals as u32 * self.refill_rate;
            self.tokens = (self.tokens + new_tokens).min(self.max_tokens);
            self.last_refill = now;
        }
    }

    fn remaining(&self) -> u32 {
        self.tokens
    }
}

#[derive(Clone)]
pub struct RateLimitState {
    buckets: Arc<Mutex<HashMap<String, TokenBucket>>>,
    config: RateLimitConfig,
}

impl RateLimitState {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            buckets: Arc::new(Mutex::new(HashMap::new())),
            config,
        }
    }

    pub fn check(&self, key: &str) -> RateLimitResult {
        let mut buckets = self.buckets.lock().unwrap();
        let bucket = buckets
            .entry(key.to_string())
            .or_insert_with(|| TokenBucket::new(&self.config));

        if bucket.try_consume() {
            RateLimitResult::Allowed {
                remaining: bucket.remaining(),
                limit: self.config.max_tokens,
            }
        } else {
            RateLimitResult::Limited {
                retry_after_secs: self.config.refill_interval_secs,
            }
        }
    }

    pub fn cleanup_stale(&self, max_age_secs: u64) {
        let mut buckets = self.buckets.lock().unwrap();
        let now = Instant::now();
        buckets.retain(|_, bucket| {
            now.duration_since(bucket.last_refill).as_secs() < max_age_secs
        });
    }
}

pub enum RateLimitResult {
    Allowed { remaining: u32, limit: u32 },
    Limited { retry_after_secs: u64 },
}

#[derive(Clone)]
pub struct RateLimitLayer {
    state: RateLimitState,
}

impl RateLimitLayer {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            state: RateLimitState::new(config),
        }
    }
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitMiddleware {
            inner,
            state: self.state.clone(),
        }
    }
}

#[derive(Clone)]
pub struct RateLimitMiddleware<S> {
    inner: S,
    state: RateLimitState,
}

impl<S> Service<Request<Body>> for RateLimitMiddleware<S>
where
    S: Service<Request<Body>, Response = Response<Body>> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let key = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        match self.state.check(&key) {
            RateLimitResult::Allowed { remaining, limit } => {
                let mut inner = self.inner.clone();
                Box::pin(async move {
                    let mut response = inner.call(req).await?;
                    let headers = response.headers_mut();
                    headers.insert(
                        "X-RateLimit-Remaining",
                        remaining.to_string().parse().unwrap(),
                    );
                    headers.insert(
                        "X-RateLimit-Limit",
                        limit.to_string().parse().unwrap(),
                    );
                    Ok(response)
                })
            }
            RateLimitResult::Limited { retry_after_secs } => {
                Box::pin(async move {
                    let body = RateLimitBody {
                        error: "rate_limited".to_string(),
                        message: "Too many requests, please try again later".to_string(),
                        retry_after: retry_after_secs,
                    };
                    Ok(
                        (StatusCode::TOO_MANY_REQUESTS, Json(body))
                            .into_response()
                            .map(Body::new),
                    )
                })
            }
        }
    }
}

#[derive(Serialize)]
struct RateLimitBody {
    error: String,
    message: String,
    retry_after: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_bucket_allows_within_limit() {
        let config = RateLimitConfig {
            max_tokens: 5,
            refill_rate: 1,
            refill_interval_secs: 1,
        };
        let mut bucket = TokenBucket::new(&config);
        for _ in 0..5 {
            assert!(bucket.try_consume());
        }
        assert!(!bucket.try_consume());
    }

    #[test]
    fn rate_limit_state_tracks_per_key() {
        let config = RateLimitConfig {
            max_tokens: 2,
            refill_rate: 1,
            refill_interval_secs: 60,
        };
        let state = RateLimitState::new(config);

        assert!(matches!(state.check("ip_a"), RateLimitResult::Allowed { .. }));
        assert!(matches!(state.check("ip_a"), RateLimitResult::Allowed { .. }));
        assert!(matches!(state.check("ip_a"), RateLimitResult::Limited { .. }));
        assert!(matches!(state.check("ip_b"), RateLimitResult::Allowed { .. }));
    }
}
