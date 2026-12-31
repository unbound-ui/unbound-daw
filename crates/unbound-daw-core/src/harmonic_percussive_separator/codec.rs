use std::collections::BTreeMap;
use std::fmt::Write;

use super::error::StemSepPlanError;
use super::model::{MAX_BAND_RULES, MaskCurveKind, SeparationMode, StemBandRule, StemSepPlan};
use super::validate::validate_stem_sep_plan;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_update(state: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *state ^= u64::from(b);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_f32(state: &mut u64, value: f32) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(state, &normalized.to_le_bytes());
}

const fn mode_to_str(mode: SeparationMode) -> &'static str {
    match mode {
        SeparationMode::HpssOnly => "hpss_only",
        SeparationMode::MidSideOnly => "mid_side_only",
        SeparationMode::HpssAndMidSide => "hpss_and_mid_side",
    }
}

fn str_to_mode(raw: &str) -> Result<SeparationMode, StemSepPlanError> {
    match raw {
        "hpss_only" => Ok(SeparationMode::HpssOnly),
        "mid_side_only" => Ok(SeparationMode::MidSideOnly),
        "hpss_and_mid_side" => Ok(SeparationMode::HpssAndMidSide),
        _ => Err(StemSepPlanError::MalformedPayload),
    }
}

const fn mask_curve_to_str(curve: MaskCurveKind) -> &'static str {
    match curve {
        MaskCurveKind::WienerPower => "wiener_power",
        MaskCurveKind::SoftRatio => "soft_ratio",
        MaskCurveKind::BinaryClamp => "binary_clamp",
    }
}

fn str_to_mask_curve(raw: &str) -> Result<MaskCurveKind, StemSepPlanError> {
    match raw {
        "wiener_power" => Ok(MaskCurveKind::WienerPower),
        "soft_ratio" => Ok(MaskCurveKind::SoftRatio),
        "binary_clamp" => Ok(MaskCurveKind::BinaryClamp),
        _ => Err(StemSepPlanError::MalformedPayload),
    }
}

fn parse_u16(raw: &str) -> Result<u16, StemSepPlanError> {
    raw.parse::<u16>()
        .map_err(|_| StemSepPlanError::MalformedPayload)
}

fn parse_u8(raw: &str) -> Result<u8, StemSepPlanError> {
    raw.parse::<u8>()
        .map_err(|_| StemSepPlanError::MalformedPayload)
}

fn parse_u32(raw: &str) -> Result<u32, StemSepPlanError> {
    raw.parse::<u32>()
        .map_err(|_| StemSepPlanError::MalformedPayload)
}

fn parse_u64(raw: &str) -> Result<u64, StemSepPlanError> {
    raw.parse::<u64>()
        .map_err(|_| StemSepPlanError::MalformedPayload)
}

fn parse_f32(raw: &str) -> Result<f32, StemSepPlanError> {
    let val = raw
        .parse::<f32>()
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    if !val.is_finite() {
        return Err(StemSepPlanError::MalformedPayload);
    }
    Ok(val)
}

fn parse_bool(raw: &str) -> Result<bool, StemSepPlanError> {
    match raw {
        "1" | "true" => Ok(true),
        "0" | "false" => Ok(false),
        _ => Err(StemSepPlanError::MalformedPayload),
    }
}

fn decode_band_rule(raw: &str) -> Result<StemBandRule, StemSepPlanError> {
    let mut parts = raw.split(',');
    let rule_id = parse_u32(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    let low_hz = parse_f32(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    let high_hz = parse_f32(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    let harmonic_bias = parse_f32(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    let mid_side_balance = parse_f32(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    let mask_exponent = parse_f32(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    let enabled = parse_bool(parts.next().ok_or(StemSepPlanError::MalformedPayload)?)?;
    if parts.next().is_some() {
        return Err(StemSepPlanError::MalformedPayload);
    }
    Ok(StemBandRule {
        rule_id,
        low_hz,
        high_hz,
        harmonic_bias,
        mid_side_balance,
        mask_exponent,
        enabled,
    })
}

pub fn encode_stem_sep_plan(plan: &StemSepPlan) -> Result<String, StemSepPlanError> {
    validate_stem_sep_plan(plan)?;
    let mut out = String::new();
    writeln!(out, "schema_version={}", plan.schema_version)
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "plan_id={}", plan.plan_id).map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "mode={}", mode_to_str(plan.mode))
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "fft_size={}", plan.fft_size).map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "hop_size={}", plan.hop_size).map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(
        out,
        "harmonic_median_frames={}",
        plan.harmonic_median_frames
    )
    .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(
        out,
        "percussive_median_bins={}",
        plan.percussive_median_bins
    )
    .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "mask_curve={}", mask_curve_to_str(plan.mask_curve))
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "mask_exponent={}", plan.mask_exponent)
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "residual_floor_db={}", plan.residual_floor_db)
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    writeln!(out, "band_count={}", plan.band_rules.len())
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    for (idx, rule) in plan.band_rules.iter().enumerate() {
        writeln!(
            out,
            "band_{idx}={},{},{},{},{},{},{}",
            rule.rule_id,
            rule.low_hz,
            rule.high_hz,
            rule.harmonic_bias,
            rule.mid_side_balance,
            rule.mask_exponent,
            if rule.enabled { 1 } else { 0 }
        )
        .map_err(|_| StemSepPlanError::MalformedPayload)?;
    }
    Ok(out)
}

pub fn decode_stem_sep_plan(raw: &str) -> Result<StemSepPlan, StemSepPlanError> {
    if raw.is_empty() {
        return Err(StemSepPlanError::MalformedPayload);
    }
    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    for line in raw.lines() {
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(StemSepPlanError::MalformedPayload);
        };
        if fields.insert(key, value).is_some() {
            return Err(StemSepPlanError::MalformedPayload);
        }
    }

    let schema_version = parse_u16(
        fields
            .remove("schema_version")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let plan_id = parse_u64(
        fields
            .remove("plan_id")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let mode = str_to_mode(
        fields
            .remove("mode")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let fft_size = parse_u16(
        fields
            .remove("fft_size")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let hop_size = parse_u16(
        fields
            .remove("hop_size")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let harmonic_median_frames = parse_u8(
        fields
            .remove("harmonic_median_frames")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let percussive_median_bins = parse_u8(
        fields
            .remove("percussive_median_bins")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let mask_curve = str_to_mask_curve(
        fields
            .remove("mask_curve")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let mask_exponent = parse_f32(
        fields
            .remove("mask_exponent")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let residual_floor_db = parse_f32(
        fields
            .remove("residual_floor_db")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )?;
    let band_count = parse_u32(
        fields
            .remove("band_count")
            .ok_or(StemSepPlanError::MalformedPayload)?,
    )? as usize;
    if band_count > MAX_BAND_RULES {
        return Err(StemSepPlanError::TooManyBandRules(band_count));
    }

    let mut band_rules = Vec::with_capacity(band_count);
    for idx in 0..band_count {
        let key = format!("band_{idx}");
        let raw_rule = fields
            .remove(key.as_str())
            .ok_or(StemSepPlanError::MalformedPayload)?;
        band_rules.push(decode_band_rule(raw_rule)?);
    }

    if !fields.is_empty() {
        return Err(StemSepPlanError::MalformedPayload);
    }

    let plan = StemSepPlan {
        schema_version,
        plan_id,
        mode,
        fft_size,
        hop_size,
        harmonic_median_frames,
        percussive_median_bins,
        mask_curve,
        mask_exponent,
        residual_floor_db,
        band_rules,
    };
    validate_stem_sep_plan(&plan)?;
    Ok(plan)
}

pub fn compute_plan_digest_fnv1a64(plan: &StemSepPlan) -> Result<u64, StemSepPlanError> {
    validate_stem_sep_plan(plan)?;
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &plan.schema_version.to_le_bytes());
    fnv1a_update(&mut hash, &plan.plan_id.to_le_bytes());
    fnv1a_update(&mut hash, mode_to_str(plan.mode).as_bytes());
    fnv1a_update(&mut hash, &plan.fft_size.to_le_bytes());
    fnv1a_update(&mut hash, &plan.hop_size.to_le_bytes());
    fnv1a_update(
        &mut hash,
        &[plan.harmonic_median_frames, plan.percussive_median_bins],
    );
    fnv1a_update(&mut hash, mask_curve_to_str(plan.mask_curve).as_bytes());
    fnv1a_f32(&mut hash, plan.mask_exponent);
    fnv1a_f32(&mut hash, plan.residual_floor_db);

    let mut rules = plan.band_rules.clone();
    rules.sort_by(|a, b| {
        a.low_hz
            .total_cmp(&b.low_hz)
            .then_with(|| a.high_hz.total_cmp(&b.high_hz))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    fnv1a_update(&mut hash, &(rules.len() as u32).to_le_bytes());
    for rule in &rules {
        fnv1a_update(&mut hash, &rule.rule_id.to_le_bytes());
        fnv1a_f32(&mut hash, rule.low_hz);
        fnv1a_f32(&mut hash, rule.high_hz);
        fnv1a_f32(&mut hash, rule.harmonic_bias);
        fnv1a_f32(&mut hash, rule.mid_side_balance);
        fnv1a_f32(&mut hash, rule.mask_exponent);
        fnv1a_update(&mut hash, &[u8::from(rule.enabled)]);
    }
    Ok(hash)
}
