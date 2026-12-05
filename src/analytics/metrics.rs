use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone)]
pub struct MetricsRegistry {
    counters: Arc<RwLock<HashMap<String, Arc<AtomicU64>>>>,
    gauges: Arc<RwLock<HashMap<String, Arc<AtomicU64>>>>,
    histograms: Arc<RwLock<HashMap<String, HistogramData>>>,
}

impl MetricsRegistry {
    pub fn new() -> Self {
        Self {
            counters: Arc::new(RwLock::new(HashMap::new())),
            gauges: Arc::new(RwLock::new(HashMap::new())),
            histograms: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn increment_counter(&self, name: &str) {
        self.increment_counter_by(name, 1).await;
    }

    pub async fn increment_counter_by(&self, name: &str, value: u64) {
        let counters = self.counters.read().await;
        if let Some(counter) = counters.get(name) {
            counter.fetch_add(value, Ordering::Relaxed);
        } else {
            drop(counters);
            let mut counters = self.counters.write().await;
            let counter = counters
                .entry(name.to_string())
                .or_insert_with(|| Arc::new(AtomicU64::new(0)));
            counter.fetch_add(value, Ordering::Relaxed);
        }
    }

    pub async fn set_gauge(&self, name: &str, value: u64) {
        let mut gauges = self.gauges.write().await;
        let gauge = gauges
            .entry(name.to_string())
            .or_insert_with(|| Arc::new(AtomicU64::new(0)));
        gauge.store(value, Ordering::Relaxed);
    }

    pub async fn observe_histogram(&self, name: &str, value: f64) {
        let mut histograms = self.histograms.write().await;
        let histogram = histograms
            .entry(name.to_string())
            .or_insert_with(HistogramData::new);
        histogram.observe(value);
    }

    pub async fn render_prometheus(&self) -> String {
        let mut output = String::new();

        let counters = self.counters.read().await;
        for (name, value) in counters.iter() {
            let v = value.load(Ordering::Relaxed);
            output.push_str(&format!(
                "# TYPE {name} counter\n{name} {v}\n"
            ));
        }

        let gauges = self.gauges.read().await;
        for (name, value) in gauges.iter() {
            let v = value.load(Ordering::Relaxed);
            output.push_str(&format!(
                "# TYPE {name} gauge\n{name} {v}\n"
            ));
        }

        let histograms = self.histograms.read().await;
        for (name, data) in histograms.iter() {
            output.push_str(&format!("# TYPE {name} summary\n"));
            output.push_str(&format!("{name}_count {}\n", data.count));
            output.push_str(&format!("{name}_sum {:.3}\n", data.sum));
            if data.count > 0 {
                output.push_str(&format!(
                    "{name}_avg {:.3}\n",
                    data.sum / data.count as f64
                ));
                output.push_str(&format!("{name}_min {:.3}\n", data.min));
                output.push_str(&format!("{name}_max {:.3}\n", data.max));
            }
        }

        output
    }
}

struct HistogramData {
    count: u64,
    sum: f64,
    min: f64,
    max: f64,
    buckets: Vec<(f64, u64)>,
}

impl HistogramData {
    fn new() -> Self {
        let bucket_boundaries = vec![
            0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
        ];
        let buckets = bucket_boundaries.into_iter().map(|b| (b, 0u64)).collect();
        Self {
            count: 0,
            sum: 0.0,
            min: f64::MAX,
            max: f64::MIN,
            buckets,
        }
    }

    fn observe(&mut self, value: f64) {
        self.count += 1;
        self.sum += value;
        if value < self.min {
            self.min = value;
        }
        if value > self.max {
            self.max = value;
        }
        for (boundary, count) in &mut self.buckets {
            if value <= *boundary {
                *count += 1;
            }
        }
    }
}

pub fn well_known_metrics() -> Vec<(&'static str, &'static str)> {
    vec![
        ("http_requests_total", "counter"),
        ("http_request_duration_seconds", "histogram"),
        ("ws_active_connections", "gauge"),
        ("proof_generation_duration_seconds", "histogram"),
        ("proof_requests_total", "counter"),
        ("proof_requests_failed_total", "counter"),
        ("attestations_active", "gauge"),
        ("attestations_expired_total", "counter"),
        ("pool_total_deposits_xlm", "gauge"),
        ("pool_total_borrows_xlm", "gauge"),
        ("credit_reports_generated_total", "counter"),
        ("disputes_filed_total", "counter"),
        ("disputes_resolved_total", "counter"),
        ("job_executions_total", "counter"),
        ("job_failures_total", "counter"),
    ]
}
