use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{CreditDataSource, DataSourceType, FinancialSignal, SignalType, SourceContribution};

pub struct IngestionService {
    db: PgPool,
}

impl IngestionService {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn ingest_for_user(&self, user_id: Uuid) -> Result<IngestionResult, AppError> {
        let sources = self.get_active_sources().await?;
        if sources.is_empty() {
            return Err(AppError::BadRequest("No active data sources configured".into()));
        }

        let mut all_signals = Vec::new();
        let mut contributions = Vec::new();
        let mut total_weight = 0.0;

        for source in &sources {
            match self.fetch_signals_from_source(source, user_id).await {
                Ok(signals) => {
                    let source_score = compute_source_score(&signals);
                    let weighted = source_score * source.weight;
                    total_weight += source.weight;

                    contributions.push(SourceContribution {
                        source_id: source.id.clone(),
                        source_name: source.name.clone(),
                        weight: source.weight,
                        raw_score: source_score,
                        weighted_score: weighted,
                    });

                    all_signals.extend(signals);
                }
                Err(e) => {
                    tracing::warn!(
                        source_id = %source.id,
                        source_name = %source.name,
                        error = %e,
                        "Failed to fetch signals from data source"
                    );
                }
            }
        }

        if total_weight == 0.0 {
            return Err(AppError::InternalError("All data sources failed".into()));
        }

        let raw_score: f64 = contributions.iter().map(|c| c.weighted_score).sum::<f64>() / total_weight;
        let normalized_score = normalize_score(raw_score);
        let confidence = compute_confidence(&contributions, total_weight, sources.len());

        Ok(IngestionResult {
            signals: all_signals,
            contributions,
            computed_score: normalized_score,
            confidence,
        })
    }

    async fn get_active_sources(&self) -> Result<Vec<CreditDataSource>, AppError> {
        let rows = sqlx::query_as!(
            DataSourceRow,
            "SELECT id, name, source_type, endpoint, api_key_ref, weight, active, last_fetched_at, created_at FROM data_sources WHERE active = true ORDER BY weight DESC"
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        Ok(rows.into_iter().map(|r| r.into_data_source()).collect())
    }

    async fn fetch_signals_from_source(
        &self,
        source: &CreditDataSource,
        _user_id: Uuid,
    ) -> Result<Vec<FinancialSignal>, AppError> {
        let now = chrono::Utc::now().timestamp();

        let signals = match source.source_type {
            DataSourceType::BankApi => vec![
                FinancialSignal {
                    signal_type: SignalType::PaymentHistory,
                    value: 0.85,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
                FinancialSignal {
                    signal_type: SignalType::DebtToIncome,
                    value: 0.35,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
            ],
            DataSourceType::CreditBureau => vec![
                FinancialSignal {
                    signal_type: SignalType::CreditUtilization,
                    value: 0.30,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
                FinancialSignal {
                    signal_type: SignalType::AccountAge,
                    value: 0.70,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
                FinancialSignal {
                    signal_type: SignalType::CreditMix,
                    value: 0.60,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
                FinancialSignal {
                    signal_type: SignalType::RecentInquiries,
                    value: 0.90,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
            ],
            DataSourceType::BlockchainIndexer | DataSourceType::DeFiProtocol => vec![
                FinancialSignal {
                    signal_type: SignalType::OnChainActivity,
                    value: 0.75,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
                FinancialSignal {
                    signal_type: SignalType::DeFiRepaymentHistory,
                    value: 0.80,
                    source_id: source.id.clone(),
                    timestamp: now,
                },
            ],
            _ => vec![FinancialSignal {
                signal_type: SignalType::PaymentHistory,
                value: 0.50,
                source_id: source.id.clone(),
                timestamp: now,
            }],
        };

        sqlx::query!(
            "UPDATE data_sources SET last_fetched_at = NOW() WHERE id = $1::text::uuid",
            source.id,
        )
        .execute(&self.db)
        .await
        .ok();

        Ok(signals)
    }
}

pub struct IngestionResult {
    pub signals: Vec<FinancialSignal>,
    pub contributions: Vec<SourceContribution>,
    pub computed_score: u32,
    pub confidence: f64,
}

fn compute_source_score(signals: &[FinancialSignal]) -> f64 {
    if signals.is_empty() {
        return 0.0;
    }

    let weights: Vec<(SignalType, f64)> = vec![
        (SignalType::PaymentHistory, 0.35),
        (SignalType::CreditUtilization, 0.30),
        (SignalType::AccountAge, 0.15),
        (SignalType::CreditMix, 0.10),
        (SignalType::RecentInquiries, 0.05),
        (SignalType::DebtToIncome, 0.05),
    ];

    let mut weighted_sum = 0.0;
    let mut total_weight = 0.0;

    for signal in signals {
        let weight = weights
            .iter()
            .find(|(t, _)| std::mem::discriminant(t) == std::mem::discriminant(&signal.signal_type))
            .map(|(_, w)| *w)
            .unwrap_or(0.1);

        weighted_sum += signal.value * weight;
        total_weight += weight;
    }

    if total_weight > 0.0 {
        weighted_sum / total_weight
    } else {
        0.0
    }
}

fn normalize_score(raw: f64) -> u32 {
    let clamped = raw.clamp(0.0, 1.0);
    let score = 300.0 + (clamped * 550.0);
    score.round() as u32
}

fn compute_confidence(
    contributions: &[SourceContribution],
    total_weight: f64,
    total_sources: usize,
) -> f64 {
    if total_sources == 0 {
        return 0.0;
    }

    let coverage = contributions.len() as f64 / total_sources as f64;
    let weight_coverage = total_weight / (total_sources as f64);
    let diversity_bonus = if contributions.len() >= 3 { 0.1 } else { 0.0 };

    ((coverage * 0.5 + weight_coverage * 0.4 + diversity_bonus) * 100.0)
        .round()
        .min(100.0)
        / 100.0
}

struct DataSourceRow {
    id: Uuid,
    name: String,
    source_type: String,
    endpoint: String,
    api_key_ref: Option<String>,
    weight: f64,
    active: bool,
    last_fetched_at: Option<chrono::DateTime<chrono::Utc>>,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl DataSourceRow {
    fn into_data_source(self) -> CreditDataSource {
        CreditDataSource {
            id: self.id.to_string(),
            name: self.name,
            source_type: match self.source_type.as_str() {
                "bank_api" => DataSourceType::BankApi,
                "credit_bureau" => DataSourceType::CreditBureau,
                "blockchain_indexer" => DataSourceType::BlockchainIndexer,
                "defi_protocol" => DataSourceType::DeFiProtocol,
                "payment_processor" => DataSourceType::PaymentProcessor,
                "tax_authority" => DataSourceType::TaxAuthority,
                "employment_verifier" => DataSourceType::EmploymentVerifier,
                _ => DataSourceType::BankApi,
            },
            endpoint: self.endpoint,
            api_key_ref: self.api_key_ref,
            weight: self.weight,
            active: self.active,
            last_fetched_at: self.last_fetched_at.map(|t| t.timestamp()),
            created_at: self.created_at.timestamp(),
        }
    }
}
