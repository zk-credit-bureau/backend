use crate::models::{CreditTier, ScoreSummary};

pub fn compute_tier(score: u32) -> CreditTier {
    CreditTier::from_score(score)
}

pub fn build_score_summary(
    current_score: u32,
    previous_score: Option<u32>,
    confidence: f64,
    last_updated: i64,
) -> ScoreSummary {
    let tier = compute_tier(current_score);
    let score_change = previous_score
        .map(|prev| current_score as i32 - prev as i32)
        .unwrap_or(0);

    let tier_name = match tier {
        CreditTier::Prime => "Prime",
        CreditTier::NearPrime => "Near Prime",
        CreditTier::Subprime => "Subprime",
        CreditTier::DeepSubprime => "Deep Subprime",
        CreditTier::Unscored => "Unscored",
    };

    // Reports are valid for 30 days
    let next_update = last_updated + 2_592_000;

    ScoreSummary {
        current_score,
        previous_score,
        score_change,
        tier: tier_name.to_string(),
        confidence,
        last_updated,
        next_update,
    }
}

pub fn score_to_risk_weight(score: u32) -> f64 {
    match score {
        740..=850 => 0.2,
        670..=739 => 0.4,
        580..=669 => 0.65,
        300..=579 => 0.9,
        _ => 1.0,
    }
}

pub fn max_borrow_amount(collateral: u64, base_ltv_bps: u32, tier_boost_bps: u32) -> u64 {
    let effective_ltv = (base_ltv_bps + tier_boost_bps).min(9500) as f64 / 10000.0;
    (collateral as f64 * effective_ltv) as u64
}
