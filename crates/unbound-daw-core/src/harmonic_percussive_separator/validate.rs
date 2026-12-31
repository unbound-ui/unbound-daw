use std::collections::BTreeSet;

use super::error::StemSepPlanError;
use super::model::{
    ALLOWED_FFT_SIZES, MAX_BAND_HZ, MAX_BAND_RULES, MAX_MASK_EXPONENT, MAX_MEDIAN_WINDOW,
    MAX_RESIDUAL_FLOOR_DB, MIN_BAND_HZ, MIN_MASK_EXPONENT, MIN_MEDIAN_WINDOW,
    MIN_RESIDUAL_FLOOR_DB, STEM_SEP_PLAN_SCHEMA_VERSION, StemBandRule, StemSepPlan,
};

fn is_valid_median_window(size: u8) -> bool {
    size >= MIN_MEDIAN_WINDOW && size <= MAX_MEDIAN_WINDOW && size % 2 == 1
}

fn is_valid_hop_size(fft_size: u16, hop_size: u16) -> bool {
    if hop_size == 0 || !hop_size.is_power_of_two() {
        return false;
    }
    let min_hop = fft_size / 8;
    let max_hop = fft_size / 2;
    hop_size >= min_hop && hop_size <= max_hop
}

pub fn validate_band_rule(rule: &StemBandRule) -> Result<(), StemSepPlanError> {
    if !rule.low_hz.is_finite()
        || !rule.high_hz.is_finite()
        || rule.low_hz < MIN_BAND_HZ
        || rule.high_hz > MAX_BAND_HZ
        || rule.low_hz >= rule.high_hz
    {
        return Err(StemSepPlanError::InvalidBandFrequencyRange(rule.rule_id));
    }
    if !rule.harmonic_bias.is_finite()
        || !(-1.0..=1.0).contains(&rule.harmonic_bias)
        || !rule.mid_side_balance.is_finite()
        || !(-1.0..=1.0).contains(&rule.mid_side_balance)
        || !rule.mask_exponent.is_finite()
        || !(MIN_MASK_EXPONENT..=MAX_MASK_EXPONENT).contains(&rule.mask_exponent)
    {
        return Err(StemSepPlanError::InvalidBandWeight(rule.rule_id));
    }
    Ok(())
}

pub fn validate_stem_sep_plan(plan: &StemSepPlan) -> Result<(), StemSepPlanError> {
    if plan.schema_version != STEM_SEP_PLAN_SCHEMA_VERSION {
        return Err(StemSepPlanError::UnsupportedSchemaVersion(
            plan.schema_version,
        ));
    }
    if !ALLOWED_FFT_SIZES.contains(&plan.fft_size) {
        return Err(StemSepPlanError::InvalidFftSize(plan.fft_size));
    }
    if !is_valid_hop_size(plan.fft_size, plan.hop_size) {
        return Err(StemSepPlanError::InvalidHopSize(plan.hop_size));
    }
    if !is_valid_median_window(plan.harmonic_median_frames)
        || !is_valid_median_window(plan.percussive_median_bins)
    {
        return Err(StemSepPlanError::InvalidMedianWindow);
    }
    if !plan.mask_exponent.is_finite()
        || !(MIN_MASK_EXPONENT..=MAX_MASK_EXPONENT).contains(&plan.mask_exponent)
    {
        return Err(StemSepPlanError::InvalidMaskExponent);
    }
    if !plan.residual_floor_db.is_finite()
        || !(MIN_RESIDUAL_FLOOR_DB..=MAX_RESIDUAL_FLOOR_DB).contains(&plan.residual_floor_db)
    {
        return Err(StemSepPlanError::InvalidResidualFloor);
    }
    if plan.band_rules.len() > MAX_BAND_RULES {
        return Err(StemSepPlanError::TooManyBandRules(plan.band_rules.len()));
    }

    let mut seen_ids = BTreeSet::new();
    let mut prev_rule: Option<(u32, f32)> = None;
    for rule in &plan.band_rules {
        validate_band_rule(rule)?;
        if !seen_ids.insert(rule.rule_id) {
            return Err(StemSepPlanError::DuplicateBandRuleId(rule.rule_id));
        }
        if let Some((prev_id, prev_high)) = prev_rule
            && rule.low_hz < prev_high
        {
            return Err(StemSepPlanError::OverlappingBandRules(
                prev_id,
                rule.rule_id,
            ));
        }
        prev_rule = Some((rule.rule_id, rule.high_hz));
    }

    Ok(())
}
